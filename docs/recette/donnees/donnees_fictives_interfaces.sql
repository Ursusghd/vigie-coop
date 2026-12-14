-- VIGIE-Coop : données FICTIVES pour que les écrans de la base centrale ne
-- soient pas vides en démonstration (Réseau de démonstration).
-- Dossiers transmis / renvoyés / à compléter dans trois agences, alertes
-- variées avec historique d'actions, statuts PPE décidés.
-- Rejouable : chaque ligne a une référence unique (DM-FX-*, AL-FX-*).
-- Toutes les personnes, numéros et pièces sont inventés.

begin;

-- 1. Dossiers d'ouverture --------------------------------------------------
insert into public.vigie_dossiers
  (reference, agence, statut, type_membre, nom, prenoms, date_naissance, npi, type_piece, numero_piece,
   piece_identite_vue, justificatif_domicile_vu, telephone, adresse, profession, employeur, revenu_mensuel_declare,
   sans_mandataire, ppe_reponse, modifie_par_nom, modifie_le, transmis_par_nom, transmis_le,
   decide_par_nom, decide_le, motif_renvoi, cree_le, reseau, coopec, beneficiaires)
values
  -- Transmis : attendent la validation de la conformité
  ('DM-FX-01', 'Agence Corporate Cotonou Centre', 'transmis', 'physique', 'AKPLOGAN', 'Murielle', '1991-07-22', 'NPI-FICTIF-0101', 'CIP', 'CIP-FICTIF-0101',
   true, true, '+229 00 00 01 01', 'Quartier fictif, Cadjèhoun, Cotonou', 'Pharmacienne', 'Pharmacie fictive du Port', 650000,
   true, 'non', 'cif.front1', now() - interval '3 hours', 'cif.front1', now() - interval '3 hours',
   null, null, null, now() - interval '1 day', 'Réseau de démonstration', 'Coopec de démonstration', '[]'),
  ('DM-FX-02', 'Agence Corporate Cotonou Centre', 'transmis', 'physique', 'HOUNSOU', 'Gérard', '1968-02-03', 'NPI-FICTIF-0102', 'Passeport', 'PSP-FICTIF-0102',
   true, true, '+229 00 00 01 02', 'Quartier fictif, Akpakpa, Cotonou', 'Directeur général', 'Société fictive des eaux', 2400000,
   true, 'lui_meme', 'cif.front1', now() - interval '90 minutes', 'cif.front1', now() - interval '90 minutes',
   null, null, null, now() - interval '2 days', 'Réseau de démonstration', 'Coopec de démonstration', '[]'),
  ('DM-FX-03', 'Agence Dantokpa', 'transmis', 'physique', 'SOSSOU', 'Euloge', '1985-11-09', 'NPI-FICTIF-0103', 'CIP', 'CIP-FICTIF-0103',
   true, false, '+229 00 00 01 03', 'Marché fictif, Dantokpa, Cotonou', 'Commerçant de tissus', null, 420000,
   true, 'non', 'charmant', now() - interval '5 hours', 'charmant', now() - interval '5 hours',
   null, null, null, now() - interval '1 day', 'Réseau de démonstration', 'Coopec de démonstration', '[]'),
  ('DM-FX-04', 'Agence Bohicon', 'transmis', 'physique', 'DJOGBÉ', 'Albertine', '1979-05-30', 'NPI-FICTIF-0104', 'CIP', 'CIP-FICTIF-0104',
   true, true, '+229 00 00 01 04', 'Quartier fictif, Bohicon', 'Productrice de maïs', 'Coopérative agricole fictive', 300000,
   true, 'famille', 'peresh', now() - interval '6 hours', 'peresh', now() - interval '6 hours',
   null, null, null, now() - interval '2 days', 'Réseau de démonstration', 'Coopec de démonstration', '[]'),
  -- Renvoyés au front officer avec un motif
  ('DM-FX-05', 'Agence Corporate Cotonou Centre', 'renvoye', 'physique', 'ADJOVI', 'Sylvain', '1993-01-15', 'NPI-FICTIF-0105', 'CIP', 'CIP-FICTIF-0105',
   true, false, '+229 00 00 01 05', 'Quartier fictif, Fidjrossè, Cotonou', 'Transitaire', null, 900000,
   true, 'non', 'cif.front1', now() - interval '1 day', 'cif.front1', now() - interval '1 day',
   'RECETTE Conformité', now() - interval '4 hours', 'Justificatif de domicile manquant ; revenu déclaré à justifier (bulletin de salaire ou relevé).', now() - interval '3 days', 'Réseau de démonstration', 'Coopec de démonstration', '[]'),
  ('DM-FX-06', 'Agence Dantokpa', 'renvoye', 'physique', 'KIKI', 'Rodrigue', '1988-09-12', 'NPI-FICTIF-0106', 'CIP', 'CIP-FICTIF-0106',
   false, true, '+229 00 00 01 06', 'Quartier fictif, Missèbo, Cotonou', 'Revendeur de pièces auto', null, 350000,
   true, 'non', 'charmant', now() - interval '2 days', 'charmant', now() - interval '2 days',
   'TCHINHOUN Thibaut', now() - interval '20 hours', 'Pièce d''identité non vue en original : faire présenter la CIP au guichet.', now() - interval '3 days', 'Réseau de démonstration', 'Coopec de démonstration', '[]'),
  ('DM-FX-07', 'Agence Bohicon', 'renvoye', 'physique', 'GNONLONFOUN', 'Aimée', '1975-03-27', 'NPI-FICTIF-0107', 'Passeport', 'PSP-FICTIF-0107',
   true, true, '+229 00 00 01 07', 'Quartier fictif, Bohicon', 'Épouse d''un député (déclaré)', null, 500000,
   true, 'famille', 'peresh', now() - interval '2 days', 'peresh', now() - interval '2 days',
   'GBAGUIDI Ursus', now() - interval '1 day', 'Lien PPE déclaré : préciser la fonction exacte et l''organisme du proche, et l''origine des fonds.', now() - interval '4 days', 'Réseau de démonstration', 'Coopec de démonstration', '[]'),
  -- À compléter (brouillons du front officer)
  ('DM-FX-08', 'Agence Corporate Cotonou Centre', 'a_completer', 'physique', 'AGOSSA', 'Prudence', '2000-12-01', 'NPI-FICTIF-0108', 'CIP', 'CIP-FICTIF-0108',
   false, false, '+229 00 00 01 08', 'Quartier fictif, Godomey', 'Étudiante', null, 50000,
   true, 'non', 'cif.front1', now() - interval '30 minutes', null, null,
   null, null, null, now() - interval '30 minutes', 'Réseau de démonstration', 'Coopec de démonstration', '[]')
on conflict (reference) do nothing;

-- Personne morale transmise, avec bénéficiaires effectifs
insert into public.vigie_dossiers
  (reference, agence, statut, type_membre, nom, prenoms, raison_sociale, forme_juridique, rccm, ifu, siege_social,
   representant_nom, representant_fonction, statuts_vus, piece_identite_vue, justificatif_domicile_vu, telephone, adresse,
   profession, revenu_mensuel_declare, sans_mandataire, ppe_reponse, modifie_par_nom, modifie_le, transmis_par_nom, transmis_le,
   cree_le, reseau, coopec, beneficiaires)
values
  ('DM-FX-09', 'Agence Corporate Cotonou Centre', 'transmis', 'morale', 'ZINSOU', 'Hervé', 'Golfe Négoce Fictif SARL', 'SARL',
   'RB/COT/FICTIF/0109', 'IFU-FICTIF-0109', 'Zone fictive du port, Cotonou', 'ZINSOU Hervé', 'Gérant', true, true, true,
   '+229 00 00 01 09', 'Zone fictive du port, Cotonou', 'Import-export de produits vivriers', 8000000, true, 'non',
   'cif.front1', now() - interval '45 minutes', 'cif.front1', now() - interval '45 minutes', now() - interval '1 day',
   'Réseau de démonstration', 'Coopec de démonstration',
   '[{"nom":"ZINSOU Hervé","nationalite":"Béninoise","part":60,"ppe":false},{"nom":"OKOU Bintou","nationalite":"Ivoirienne","part":40,"ppe":false}]')
on conflict (reference) do nothing;

-- 2. Alertes ----------------------------------------------------------------
insert into public.vigie_alertes
  (reference, gravite, categorie, recue_le, client, comptes, motifs, montant, fondement,
   lue_par_nom, lue_le, prise_en_charge_nom, prise_en_charge_le, company_id, source, cle_source)
values
  ('AL-FX-01', 'critique', 'seuil réglementaire espèces', now() - interval '2 hours', 'Cotonou Digital Services SAS', '00300000001',
   array['Dépôt en espèces de 21 500 000 FCFA au guichet (≥ 20 000 000 FCFA) : virement ou chèque obligatoire',
         'Opération du jour, agence Corporate Cotonou Centre (données fictives)'],
   21500000, 'Décision n°003/28-03-2024/CM/UMOA, art. 4', null, null, null, null, 3, 'base', 'fictif:AL-FX-01'),
  ('AL-FX-02', 'elevee', 'fractionnement suspect', now() - interval '5 hours', 'YAROUBA Moussa', 'CPT-P005',
   array['Cumul du jour apprécié par personne : 15 300 000 FCFA sur 5 dépôts de 2 900 000 à 3 200 000 FCFA — déclaration obligatoire',
         'Dépôts répartis sur deux guichets en moins de 3 heures'],
   15300000, 'Loi 2024-01, art. 17 i) ; Décision 021/2023, art. 8', 'GBAGUIDI Ursus', now() - interval '4 hours', null, null, 12, 'base', 'fictif:AL-FX-02'),
  ('AL-FX-03', 'elevee', 'virement vers juridiction à risque', now() - interval '1 day', 'Atlantic Pharma Distribution SA', '00400000002',
   array['Virement sortant de 7 800 000 FCFA vers un pays de la liste grise du GAFI',
         'Bénéficiaire jamais vu dans l''historique du client'],
   7800000, 'Loi 2024-01, art. 29', 'TCHINHOUN Thibaut', now() - interval '20 hours', 'TCHINHOUN Thibaut', now() - interval '19 hours', 4, 'base', 'fictif:AL-FX-03'),
  ('AL-FX-04', 'moderee', 'comportement inhabituel', now() - interval '1 day 3 hours', 'ZANNOU Firmine', 'CPT-P008',
   array['Retrait de 1 450 000 FCFA, seuil appris Q3 + 3 × IQR : 610 000 FCFA (médiane 180 000 FCFA, confiance établie)',
         'Opération au guichet un dimanche à 19 h 40'],
   1450000, 'Profilage comportemental (référence propre au client)', 'RECETTE Conformité', now() - interval '1 day', 'RECETTE Conformité', now() - interval '23 hours', 15, 'base', 'fictif:AL-FX-04'),
  ('AL-FX-05', 'elevee', 'compte mule (compte de passage)', now() - interval '2 days', 'Mono Énergie Solaire SARL', '00500000001',
   array['12 virements entrants de tiers différents en 48 h, aussitôt retirés en espèces (94 % du total)',
         'Solde ramené à moins de 10 000 FCFA après chaque série'],
   9600000, 'Loi 2024-01, art. 17 ; lignes directrices CENTIF (comptes de passage)', 'GBAGUIDI Ursus', now() - interval '2 days', 'GBAGUIDI Ursus', now() - interval '47 hours', 5, 'base', 'fictif:AL-FX-05'),
  ('AL-FX-06', 'moderee', 'mandataire multiple', now() - interval '3 hours', 'Riviera Palace Hôtel SA', '00700000001',
   array['Le même mandataire (NPI-FICTIF-0999) opère sur 4 comptes de titulaires sans lien déclaré'],
   2300000, 'Loi 2024-01, art. 20 (identification du mandataire)', null, null, null, null, 7, 'base', 'fictif:AL-FX-06'),
  ('AL-FX-07', 'moderee', 'identification incomplète', now() - interval '6 hours', 'BOSSOU Larissa', 'CPT-P012',
   array['Pièce d''identité expirée depuis 4 mois', 'Mise à jour du dossier KYC requise avant toute nouvelle opération'],
   0, 'Loi 2024-01, art. 18 (mise à jour des éléments d''identification)', null, null, null, null, 55, 'base', 'fictif:AL-FX-07')
on conflict (reference) do nothing;

-- 3. Historique d'actions sur les alertes prises en charge ---------------
insert into public.vigie_actions (alerte_id, code, libelle, motif, auteur_id, auteur_nom, agence, horodatage)
select a.id, v.code, v.libelle, v.motif, p.id, p.nom, p.agence, a.recue_le + v.decalage
  from (values
    ('AL-FX-03', 'prendre_en_charge', 'Prise en charge', 'Analyse du bénéficiaire et du contrat commercial', 'thibaut', interval '5 hours'),
    ('AL-FX-03', 'demander_complement', 'Demande de complément', 'Facture pro forma et contrat avec le fournisseur demandés au client', 'thibaut', interval '6 hours'),
    ('AL-FX-03', 'surveillance_renforcee', 'Surveillance renforcée', 'Vigilance renforcée 6 mois (juridiction liste grise GAFI)', 'thibaut', interval '7 hours'),
    ('AL-FX-04', 'prendre_en_charge', 'Prise en charge', 'Contact du client prévu', 'recette.conformite', interval '4 hours'),
    ('AL-FX-04', 'consigner', 'Note consignée', 'Le client explique un achat de matériel agricole ; justificatif attendu', 'recette.conformite', interval '5 hours'),
    ('AL-FX-05', 'prendre_en_charge', 'Prise en charge', 'Schéma de compte de passage à analyser', 'ursus', interval '1 hour'),
    ('AL-FX-05', 'suspendre_operation', 'Opération suspendue', 'Retrait en espèces en attente le temps de l''analyse', 'ursus', interval '2 hours'),
    ('AL-FX-05', 'escalader', 'Escaladé', 'Transmis au responsable conformité : déclaration de soupçon envisagée', 'ursus', interval '3 hours')
  ) v(ref, code, libelle, motif, ident, decalage)
  join public.vigie_alertes a on a.reference = v.ref
  join public.vigie_profils p on p.identifiant = v.ident
on conflict (alerte_id, code) do nothing;

-- 4. Statuts PPE décidés ----------------------------------------------------
insert into public.vigie_ppe (company_id, chemin, fonction, motif, reference_legale, statut, origine_patrimoine, origine_fonds,
                              motif_decision, decide_par_nom, decide_le, reevaluation, detecte_le)
values
  (7, 'beneficiaire', 'Membre d''une assemblée parlementaire', 'Bénéficiaire effectif politiquement exposé (fictif) : actionnaire à 35 %.',
   'Loi 2024-01 art. 2 pt 41', 'autorisee', 'Revenus hôteliers et dividendes déclarés depuis 2015', 'Chiffre d''affaires de l''hôtel',
   'Relation autorisée par la direction après justification du patrimoine ; surveillance renforcée.', 'TCHINHOUN Thibaut',
   now() - interval '10 days', (current_date + interval '3 years')::date, now() - interval '12 days'),
  (12, 'fonction_declaree', 'Directeur général d''un établissement public', 'Profession déclarée « DG office public » rapprochée de la fonction PPE (fictif).',
   'Loi 2024-01 art. 2 pt 41', 'ecartee', null, null,
   'Homonymie de fonction : le client dirige une entreprise privée, pas un établissement public (attestation vue).', 'GBAGUIDI Ursus',
   now() - interval '6 days', null, now() - interval '7 days')
on conflict (company_id) do nothing;

commit;

select json_build_object(
  'dossiers', (select json_agg(x) from (select statut, count(*) from public.vigie_dossiers where reference like 'DM-FX-%' group by 1) x),
  'alertes', (select count(*) from public.vigie_alertes where reference like 'AL-FX-%'),
  'actions', (select count(*) from public.vigie_actions a join public.vigie_alertes l on l.id = a.alerte_id where l.reference like 'AL-FX-%'),
  'ppe', (select json_agg(x) from (select statut, count(*) from public.vigie_ppe group by 1) x));
