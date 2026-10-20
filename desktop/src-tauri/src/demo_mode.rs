// Source de vérité unique pour l'amorçage des données de démonstration
// (clients, comptes, transactions et identités fictifs). Les référentiels
// légitimes (liste ONU embarquée, fonctions PPE, sources de listes,
// catégories de profilage) sont chargés quelle que soit cette option.
//
// Lue au démarrage dans `run()` (lib.rs) puis transmise aux `open()` des
// modules : aucun module ne relit la variable lui-même.

/// Variable d'environnement qui pilote l'amorçage de démonstration.
pub const VARIABLE_DONNEES_DEMO: &str = "VIGIE_DONNEES_DEMO";

/// `false` si `VIGIE_DONNEES_DEMO` vaut "0", "false" ou "non" (casse et
/// espaces ignorés). Absente ou toute autre valeur : `true`, pour que la
/// démonstration existante continue de démarrer sans configuration.
pub fn donnees_demo_actives() -> bool {
    interpreter(std::env::var(VARIABLE_DONNEES_DEMO).ok().as_deref())
}

fn interpreter(valeur: Option<&str>) -> bool {
    match valeur {
        None => true,
        Some(valeur) => !matches!(normaliser(valeur).as_str(), "0" | "false" | "non"),
    }
}

/// Casse et espaces ignorés : même lecture pour toutes les variables
/// d'environnement oui/non de VIGIE-Coop.
fn normaliser(valeur: &str) -> String {
    valeur.trim().to_lowercase()
}

/// Lecture d'une option désactivée par défaut (par exemple
/// `VIGIE_API_RESEAU`, voir api.rs) : `true` seulement si la valeur est
/// "1", "true" ou "oui". Absente ou toute autre valeur : `false`.
pub fn est_affirmatif(valeur: Option<&str>) -> bool {
    valeur.is_some_and(|valeur| matches!(normaliser(valeur).as_str(), "1" | "true" | "oui"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absente_la_demo_reste_active() {
        assert!(interpreter(None));
    }

    #[test]
    fn les_valeurs_de_desactivation_sont_reconnues() {
        for valeur in ["0", "false", "FALSE", "non", " Non "] {
            assert!(!interpreter(Some(valeur)), "{valeur:?} doit désactiver la démo");
        }
    }

    #[test]
    fn toute_autre_valeur_laisse_la_demo_active() {
        for valeur in ["1", "true", "oui", ""] {
            assert!(interpreter(Some(valeur)), "{valeur:?} doit laisser la démo active");
        }
    }
}
