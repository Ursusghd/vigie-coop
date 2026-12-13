> **Retiré le 14 décembre 2026.** Le mode démonstration n'existe plus : ces
> comptes ne sont plus créés et sont supprimés au démarrage d'un poste qui
> les avait. Ils ne reviennent qu'en développement, avec
> `VIGIE_DONNEES_DEMO=1`. Utiliser les comptes de la base centrale.

# Identifiants de démonstration

### VIGIE-Coop, comptes fictifs pour tester l'application

> Ces comptes sont créés par le backend Rust dans `vigie-coop-auth.sqlite` au premier démarrage,
> **uniquement si les données de démonstration sont actives** (`VIGIE_DONNEES_DEMO`, README §16).
> Seule l'empreinte PBKDF2 du mot de passe est stockée (`src-tauri/src/auth.rs`). Sans données de
> démo, aucun compte n'existe : l'écran de connexion propose de créer le premier agent de
> conformité (mot de passe de 12 caractères minimum).
>
> À transmettre aux testeurs **en message privé uniquement**.

| Rôle | Identifiant | Mot de passe | Nom affiché |
|---|---|---|---|
| Front officer | `front.dantokpa` | `demo` | AHOUANSOU Rachidatou |
| Agent de conformité | `conformite.dantokpa` | `demo` | KOSSOU A. |
| Superadmin (journal des actions seulement) | `superadmin.dantokpa` | `demo` | Superadmin de démonstration |

Après connexion, chacun est redirigé automatiquement vers l'accueil de son rôle : le front officer
sur la file des nouveaux membres, l'agent de conformité sur la file des alertes.
