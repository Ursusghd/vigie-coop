-- VIGIE-Coop : jeu de démonstration de la base centrale.
--
-- TOUT est fictif : noms, numéros de compte, NPI, téléphones, montants. Les
-- quatre alertes reprennent celles de mobile/src/data.ts. Aucune donnée
-- personnelle réelle ne doit être ajoutée à cette base (exigence CIF S08).
--
-- Rejouable : remet les alertes et les dossiers dans leur état de départ et
-- efface les dispositions prises pendant un test. Le journal, lui, n'est
-- jamais effacé.

delete from public.vigie_actions;
delete from public.vigie_alertes;
delete from public.vigie_dossiers;

insert into public.vigie_alertes
  (reference, gravite, categorie, recue_le, echeance, client, comptes, motifs, montant, fondement,
   lue_par_nom, lue_le, prise_en_charge_nom, prise_en_charge_le)
values
  ('AL-010', 'critique', 'compte mule', now() - interval '26 minutes', now() + interval '214 minutes',
   'AGBODJAN Firmin', 'CP-12044 · CP-12088',
   array['Huit comptes alimentent un mandataire unique en 36 heures',
         'Reversement global de 23 180 000 FCFA vers le titulaire',
         'Aucun lien familial déclaré sur le mandataire pivot'],
   23180000, 'Concentration de flux par mandataire commun et reversement au dessus du seuil déclaratif.',
   null, null, null, null),
  ('AL-001', 'critique', 'sanctions', now() - interval '193 minutes', now() + interval '47 minutes',
   'KOFFI Jean', 'CP-10245 · CP-10389 · CP-10502',
   array['Correspondance probable sur liste de sanctions (jeu de démonstration fictif)',
         'Cumul journalier de 14 850 000 FCFA sur trois comptes'],
   14850000, 'Correspondance de liste à trancher et cumul proche du seuil déclaratif.',
   null, null, null, null),
  ('AL-011', 'elevee', 'compte mule', now() - interval '58 minutes', now() + interval '540 minutes',
   'MEDJI Constant', 'CP-14900',
   array['Sept dépôts de mandataires distincts en moins de 4 heures',
         'Aucun montant unitaire au dessus de 300 000 FCFA'],
   1530000, 'Fractionnement de versements sous les seuils et mandataires récemment ajoutés.',
   null, null, null, null),
  ('AL-003', 'moderee', 'profil', now() - interval '320 minutes', null,
   'SOGLO Bernard', 'CP-11002',
   array['Activité 23 fois supérieure au revenu déclaré'],
   4100000, 'Écart entre le profil déclaré et l''activité constatée.',
   'ZINSOU M. (fictif)', now() - interval '200 minutes', 'ZINSOU M. (fictif)', now() - interval '190 minutes');

insert into public.vigie_dossiers
  (reference, agence, statut, nom, prenoms, date_naissance, npi,
   type_piece, numero_piece, piece_identite_vue, justificatif_domicile_vu,
   telephone, adresse, profession, employeur, revenu_mensuel_declare,
   sans_mandataire, mandataire_nom, mandataire_npi, mandataire_lien)
values
  -- Presque complet : il ne manque que le justificatif de domicile.
  ('DM-001', 'Agence Dantokpa', 'a_completer', 'HOUNKPATIN', 'Rosine', '1989-04-12', 'NPI-FICTIF-0001',
   'CIP', 'CIP-FICTIF-0001', true, false,
   '+229 00 00 00 01', 'Quartier fictif, Cotonou', 'Commerçante', null, 180000,
   true, null, null, null),
  -- Mandataire à identifier.
  ('DM-002', 'Agence Dantokpa', 'a_completer', 'ADJOVI', 'Marcel', '1976-11-03', 'NPI-FICTIF-0002',
   'CIP', 'CIP-FICTIF-0002', true, true,
   '+229 00 00 00 02', 'Quartier fictif, Abomey-Calavi', 'Transporteur', null, 250000,
   false, 'ADJOVI Clarisse', null, null),
  -- Dossier tout juste ouvert : presque tout manque.
  ('DM-003', 'Agence Dantokpa', 'a_completer', 'DOSSOU', 'Rachelle', '1995-07-21', 'NPI-FICTIF-0003',
   null, null, false, false,
   null, null, null, null, null,
   false, null, null, null),
  -- Profession et revenu manquants.
  ('DM-004', 'Agence Bohicon', 'a_completer', 'TOSSOU', 'Bienvenu', '1982-01-30', 'NPI-FICTIF-0004',
   'Passeport', 'PP-FICTIF-0004', true, true,
   '+229 00 00 00 04', 'Quartier fictif, Bohicon', null, null, null,
   true, null, null, null),
  -- Déjà transmis : visible côté conformité dès le départ.
  ('DM-005', 'Agence Bohicon', 'transmis', 'GANDONOU', 'Estelle', '1991-09-09', 'NPI-FICTIF-0005',
   'CIP', 'CIP-FICTIF-0005', true, true,
   '+229 00 00 00 05', 'Quartier fictif, Bohicon', 'Couturière', null, 95000,
   true, null, null, null);

update public.vigie_dossiers
   set transmis_par_nom = 'Jeu de démonstration', transmis_le = now() - interval '2 hours'
 where reference = 'DM-005';
