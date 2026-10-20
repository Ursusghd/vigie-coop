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
        Some(valeur) => !matches!(
            valeur.trim().to_lowercase().as_str(),
            "0" | "false" | "non"
        ),
    }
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
