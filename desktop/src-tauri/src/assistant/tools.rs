use crate::network::NetworkState;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientProfileContext {
    pub client_id: String,
    pub display_name: String,
    pub client_type: String,
    pub npi_or_rccm: String,
    pub profession_or_activity: String,
    pub declared_income: i64,
    pub behavioral_segment: String,
    pub personal_threshold: i64,
    pub legal_ceiling: i64,
    pub observed_volume: i64,
    pub profile_confidence: String,
    pub profile_operations: u32,
    pub last_profile_update: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountContext {
    pub account_number: String,
    pub balance: i64,
    pub status: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertContext {
    pub id: String,
    pub severity: String,
    pub category: String,
    pub status: String,
    pub triggered_at: String,
    pub explanation: String,
    pub basis: String,
    pub signals: Vec<String>,
    pub transaction_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionContext {
    pub id: String,
    pub occurred_at: String,
    pub account_number: String,
    pub operation_type: String,
    pub direction: String,
    pub amount: i64,
    pub counterparty: Option<String>,
    pub agent: String,
    pub branch: String,
    pub linked_to_alert: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseScope {
    pub profile: ClientProfileContext,
    pub accounts: Vec<AccountContext>,
    pub alert: Option<AlertContext>,
    pub transactions: Vec<TransactionContext>,
    pub network_party_id: Option<String>,
}

impl CaseScope {
    pub fn validate(&self) -> Result<(), String> {
        if self.profile.client_id.trim().is_empty() || self.profile.display_name.trim().is_empty() {
            return Err("Le dossier client est incomplet".to_string());
        }
        if self.accounts.len() > 30 {
            return Err("Le contexte contient trop de comptes".to_string());
        }
        if self.transactions.len() > 500 {
            return Err("Le contexte contient trop de transactions".to_string());
        }
        let serialized_size = serde_json::to_vec(self)
            .map_err(|error| format!("Le contexte du dossier est invalide : {error}"))?
            .len();
        if serialized_size > 1_000_000 {
            return Err("Le contexte du dossier dépasse la taille autorisée".to_string());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ToolName {
    Profile,
    Accounts,
    Alert,
    Transactions,
    TransactionStats,
    Counterparties,
    Signals,
    Relations,
}

impl ToolName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Profile => "client_profile",
            Self::Accounts => "client_accounts",
            Self::Alert => "compliance_alert",
            Self::Transactions => "transactions",
            Self::TransactionStats => "transaction_statistics",
            Self::Counterparties => "counterparties",
            Self::Signals => "detected_signals",
            Self::Relations => "network_relations",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ToolMemory {
    pub last_tools: Vec<String>,
    pub window_days: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct ToolPlan {
    pub tools: BTreeSet<ToolName>,
    pub window_days: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolResult {
    pub tool: String,
    pub data: Value,
}

pub fn plan_tools(question: &str, memory: &ToolMemory) -> ToolPlan {
    let normalized = normalize(question);
    let mut tools = BTreeSet::new();
    let window_days = parse_window_days(&normalized)
        .or(memory.window_days)
        .unwrap_or(30)
        .clamp(1, 3650);

    if contains_any(
        &normalized,
        &[
            "alerte",
            "pourquoi",
            "declenche",
            "motif",
            "signal",
            "anomalie",
        ],
    ) {
        tools.extend([ToolName::Alert, ToolName::Signals]);
    }
    if contains_any(
        &normalized,
        &[
            "dossier",
            "resume",
            "client",
            "profil",
            "indicateur",
            "seuil",
            "revenu",
        ],
    ) {
        tools.insert(ToolName::Profile);
    }
    if contains_any(&normalized, &["compte", "solde", "iban"]) {
        tools.insert(ToolName::Accounts);
    }
    if contains_any(
        &normalized,
        &[
            "transaction",
            "operation",
            "activite",
            "montant",
            "versement",
            "depot",
            "retrait",
            "virement",
            "mois",
            "jour",
            "semaine",
            "periode",
        ],
    ) {
        tools.extend([ToolName::Transactions, ToolName::TransactionStats]);
    }
    if contains_any(
        &normalized,
        &[
            "contrepartie",
            "beneficiaire",
            "destinataire",
            "emetteur",
            "source",
        ],
    ) {
        tools.extend([ToolName::Counterparties, ToolName::TransactionStats]);
    }
    if contains_any(
        &normalized,
        &[
            "relation",
            "reseau",
            "mandataire",
            "societe",
            "beneficiaire effectif",
        ],
    ) {
        tools.insert(ToolName::Relations);
    }
    if contains_any(
        &normalized,
        &[
            "recommand",
            "action immediate",
            "que faire",
            "prochaine etape",
            "priorite",
        ],
    ) {
        tools.extend([
            ToolName::Profile,
            ToolName::Accounts,
            ToolName::Alert,
            ToolName::Signals,
            ToolName::TransactionStats,
            ToolName::Counterparties,
            ToolName::Relations,
        ]);
    }

    if tools.is_empty() && normalized.starts_with("et ") {
        for previous in &memory.last_tools {
            if let Some(tool) = from_name(previous) {
                tools.insert(tool);
            }
        }
    }
    if tools.is_empty() {
        tools.extend([ToolName::Profile, ToolName::Alert]);
    }

    ToolPlan { tools, window_days }
}

pub fn execute_tools(
    plan: &ToolPlan,
    scope: &CaseScope,
    network: &NetworkState,
    max_transactions: usize,
) -> Vec<ToolResult> {
    let filtered_transactions = transactions_in_window(&scope.transactions, plan.window_days);
    plan.tools
        .iter()
        .map(|tool| {
            let data = match tool {
                ToolName::Profile => json!({
                    "available": true,
                    "profile": scope.profile,
                    "notice": "Profil calculé par VIGIE-Coop ; ce n'est pas une preuve d'activité illicite."
                }),
                ToolName::Accounts => json!({
                    "available": !scope.accounts.is_empty(),
                    "accounts": scope.accounts,
                    "consolidatedBalance": scope.accounts.iter().map(|account| account.balance).sum::<i64>()
                }),
                ToolName::Alert => match &scope.alert {
                    Some(alert) => json!({ "available": true, "alert": alert }),
                    None => json!({ "available": false, "missing": "Aucune alerte disponible dans ce dossier." }),
                },
                ToolName::Transactions => {
                    let selected = filtered_transactions
                        .iter()
                        .take(max_transactions)
                        .cloned()
                        .collect::<Vec<_>>();
                    json!({
                        "available": !selected.is_empty(),
                        "periodDays": plan.window_days,
                        "returned": selected.len(),
                        "totalMatching": filtered_transactions.len(),
                        "truncated": filtered_transactions.len() > selected.len(),
                        "transactions": selected
                    })
                }
                ToolName::TransactionStats => transaction_stats(&filtered_transactions, plan.window_days),
                ToolName::Counterparties => counterparties(&filtered_transactions, plan.window_days),
                ToolName::Signals => signals(scope),
                ToolName::Relations => match scope.network_party_id.as_deref() {
                    Some(party_id) => match network.graph(party_id, 2) {
                        Ok(graph) => serde_json::to_value(graph).unwrap_or_else(|_| json!({
                            "available": false,
                            "missing": "Le graphe n'a pas pu être sérialisé."
                        })),
                        Err(error) => json!({ "available": false, "missing": error }),
                    },
                    None => json!({
                        "available": false,
                        "missing": "Aucune correspondance avec le module réseau n'est disponible pour ce client."
                    }),
                },
            };
            ToolResult {
                tool: tool.as_str().to_string(),
                data,
            }
        })
        .collect()
}

fn transaction_stats(transactions: &[&TransactionContext], window_days: i64) -> Value {
    if transactions.is_empty() {
        return json!({
            "available": false,
            "periodDays": window_days,
            "missing": "Aucune transaction disponible sur la période demandée."
        });
    }
    let total: i64 = transactions
        .iter()
        .map(|transaction| transaction.amount)
        .sum();
    let maximum = transactions
        .iter()
        .max_by_key(|transaction| transaction.amount)
        .copied();
    let alert_count = transactions
        .iter()
        .filter(|transaction| transaction.linked_to_alert)
        .count();
    json!({
        "available": true,
        "periodDays": window_days,
        "operationCount": transactions.len(),
        "totalAmount": total,
        "averageAmount": total / transactions.len() as i64,
        "alertLinkedCount": alert_count,
        "largestOperation": maximum
    })
}

fn counterparties(transactions: &[&TransactionContext], window_days: i64) -> Value {
    let mut grouped: BTreeMap<String, (usize, i64)> = BTreeMap::new();
    for transaction in transactions {
        let Some(counterparty) = transaction.counterparty.as_deref() else {
            continue;
        };
        if counterparty.trim().is_empty() || counterparty.eq_ignore_ascii_case("guichet") {
            continue;
        }
        let entry = grouped.entry(counterparty.to_string()).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += transaction.amount;
    }
    let mut values = grouped
        .into_iter()
        .map(|(name, (operation_count, total_amount))| {
            json!({
                "name": name,
                "operationCount": operation_count,
                "totalAmount": total_amount
            })
        })
        .collect::<Vec<_>>();
    values.sort_by_key(|value| -value["totalAmount"].as_i64().unwrap_or_default());
    values.truncate(10);
    json!({
        "available": !values.is_empty(),
        "periodDays": window_days,
        "counterparties": values,
        "missing": if values.is_empty() { Some("Aucune contrepartie nominative disponible sur la période.") } else { None }
    })
}

fn signals(scope: &CaseScope) -> Value {
    let mut detected = scope
        .alert
        .as_ref()
        .map(|alert| alert.signals.clone())
        .unwrap_or_default();
    if scope.profile.declared_income > 0 {
        let ratio = scope.profile.observed_volume as f64 / scope.profile.declared_income as f64;
        if ratio >= 5.0 {
            detected.push(format!(
                "Volume observé égal à {:.1} fois le revenu déclaré.",
                ratio
            ));
        }
    }
    if scope.profile.profile_confidence == "en_construction" {
        detected.push("Profil comportemental encore en construction.".to_string());
    }
    json!({
        "available": !detected.is_empty(),
        "signals": detected,
        "notice": "Ces signaux sont des éléments d'analyse et non des preuves."
    })
}

fn transactions_in_window(
    transactions: &[TransactionContext],
    window_days: i64,
) -> Vec<&TransactionContext> {
    let cutoff = Utc::now() - Duration::days(window_days);
    let mut filtered = transactions
        .iter()
        .filter(|transaction| {
            DateTime::parse_from_rfc3339(&transaction.occurred_at)
                .map(|date| date.with_timezone(&Utc) >= cutoff)
                .unwrap_or(true)
        })
        .collect::<Vec<_>>();
    filtered.sort_by(|left, right| right.occurred_at.cmp(&left.occurred_at));
    filtered
}

fn parse_window_days(question: &str) -> Option<i64> {
    if question.contains("trois derniers mois")
        || question.contains("3 derniers mois")
        || question.contains("sur 3 mois")
    {
        return Some(90);
    }
    if question.contains("six derniers mois")
        || question.contains("6 derniers mois")
        || question.contains("sur 6 mois")
    {
        return Some(180);
    }
    if question.contains("douze derniers mois")
        || question.contains("12 derniers mois")
        || question.contains("un an")
    {
        return Some(365);
    }
    if question.contains("sept derniers jours")
        || question.contains("7 derniers jours")
        || question.contains("semaine")
    {
        return Some(7);
    }
    if question.contains("aujourd") || question.contains("24 heures") {
        return Some(1);
    }
    if question.contains("mois") {
        return Some(30);
    }
    None
}

fn from_name(name: &str) -> Option<ToolName> {
    match name {
        "client_profile" => Some(ToolName::Profile),
        "client_accounts" => Some(ToolName::Accounts),
        "compliance_alert" => Some(ToolName::Alert),
        "transactions" => Some(ToolName::Transactions),
        "transaction_statistics" => Some(ToolName::TransactionStats),
        "counterparties" => Some(ToolName::Counterparties),
        "detected_signals" => Some(ToolName::Signals),
        "network_relations" => Some(ToolName::Relations),
        _ => None,
    }
}

fn contains_any(value: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| value.contains(needle))
}

fn normalize(value: &str) -> String {
    value
        .to_lowercase()
        .replace(['é', 'è', 'ê', 'ë'], "e")
        .replace(['à', 'â', 'ä'], "a")
        .replace(['î', 'ï'], "i")
        .replace(['ô', 'ö'], "o")
        .replace(['ù', 'û', 'ü'], "u")
        .replace('ç', "c")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_only_relevant_tools_for_alert_explanation() {
        let plan = plan_tools(
            "Pourquoi cette alerte a été générée ?",
            &ToolMemory::default(),
        );
        assert_eq!(
            plan.tools,
            BTreeSet::from([ToolName::Alert, ToolName::Signals])
        );
    }

    #[test]
    fn follow_up_reuses_transaction_tools_and_changes_period() {
        let memory = ToolMemory {
            last_tools: vec![
                "transactions".to_string(),
                "transaction_statistics".to_string(),
            ],
            window_days: Some(30),
        };
        let plan = plan_tools("Et sur les trois derniers mois ?", &memory);
        assert_eq!(plan.window_days, 90);
        assert!(plan.tools.contains(&ToolName::Transactions));
        assert!(plan.tools.contains(&ToolName::TransactionStats));
    }

    #[test]
    fn recommendations_collect_decision_support_without_deciding() {
        let plan = plan_tools(
            "Quelles actions immédiates recommandes-tu ?",
            &ToolMemory::default(),
        );
        assert!(plan.tools.contains(&ToolName::Alert));
        assert!(plan.tools.contains(&ToolName::Relations));
        assert!(plan.tools.contains(&ToolName::TransactionStats));
    }
}
