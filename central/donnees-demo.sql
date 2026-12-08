-- VIGIE-Coop : remise à zéro du jeu de test de la base centrale.
--
-- TOUT est fictif. À rejouer avant chaque séance de test, après schema.sql,
-- liaison.sql et donnees-enrichies.sql :
--   - efface les dispositions prises et remet les alertes à « non lue » ;
--   - supprime les clients nés d'un dossier validé pendant un test ;
--   - remet les 5 dossiers membres et les pièces dans leur état de départ.
-- Le journal n'est jamais effacé.

delete from public.vigie_actions;
delete from public.vigie_alertes where source in ('demo', 'base');
update public.vigie_alertes
   set lue_par_nom = null, lue_le = null, prise_en_charge_nom = null, prise_en_charge_le = null;
select public.vigie__reprendre_alerte(a) from public.aml_alerts a;

delete from public.vigie_dossiers;
delete from public.accounts where company_id in (select id from public.companies where client_number like 'MBR-%');
delete from public.companies where client_number like 'MBR-%';

-- Pièces renouvelées pendant un test : état de départ.
update public.kyc_documents k set issued_date = date '2021-10-04', expiry_date = date '2026-10-04', status = 'expired'
  from public.companies c
 where c.id = k.company_id and c.client_number in ('VIG-P003', 'VIG-P005') and k.doc_type = 'Pièce d''identité';
update public.kyc_documents k set issued_date = null, expiry_date = null, status = 'missing'
  from public.companies c
 where c.id = k.company_id and c.client_number = 'VIG-P008' and k.doc_type = 'Justificatif de domicile';

update public.kyc_documents k set issued_date = date '2025-01-15', expiry_date = date '2026-06-30', status = 'expired'
  from public.companies c
 where c.id = k.company_id and c.legal_name = 'Mono Énergie Solaire SARL' and k.doc_type = 'Bilan N-1';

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

-- Circuit PPE (ppe.sql) : DM-005, déjà transmis, a répondu « non » à la
-- question PPE ; les cas PPE dont l'alerte vient d'être effacée sont repris.
do $$
begin
  if to_regprocedure('public.vigie__ppe_reprendre()') is not null then
    update public.vigie_dossiers set ppe_reponse = 'non' where reference = 'DM-005';
    perform public.vigie__ppe_reprendre();
  end if;
  -- Listes officielles de PPE (ppe-listes.sql) : les cas effacés sont repris.
  if to_regprocedure('public.vigie__ppe_comparer(bigint)') is not null then
    perform public.vigie__ppe_comparer(null);
  end if;
end
$$;
