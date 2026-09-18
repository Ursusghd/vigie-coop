-- Contrepartie d'une opération — appliquée une seule fois (PRAGMA user_version = 2).
--
-- Manque relevé après coup : sans contrepartie, un virement n'est qu'un
-- montant, et le moteur ne sait pas distinguer deux situations très
-- différentes.
--
-- 1. Le virement INTERNE, d'un compte de la personne vers un autre de ses
--    comptes. Ce n'est pas de l'activité économique : c'est le même argent
--    qui se déplace. Depuis que les seuils s'apprécient par personne, le
--    compter dans le cumul journalier reviendrait à compter deux fois la
--    même somme et à produire des alertes fausses. Il est donc retiré du
--    cumul légal, mais reste visible dans le profil : déplacer des fonds
--    entre ses comptes juste avant un retrait est en soi un comportement
--    qu'un agent doit pouvoir voir.
--
-- 2. Le virement EXTERNE, vers un tiers. Là, la contrepartie compte : un
--    bénéficiaire jamais vu dans la baseline du client est un facteur de
--    contexte, au même titre qu'une ville ou un canal inhabituels.

ALTER TABLE profil_transactions ADD COLUMN compte_contrepartie TEXT;

CREATE INDEX IF NOT EXISTS idx_profil_tx_contrepartie
    ON profil_transactions (compte_contrepartie) WHERE compte_contrepartie IS NOT NULL;

-- Bénéficiaires habituels appris sur la baseline, au même titre que les
-- villes et les canaux habituels déjà stockés.
ALTER TABLE profil_baseline ADD COLUMN beneficiaires_habituels_json TEXT NOT NULL DEFAULT '[]';
