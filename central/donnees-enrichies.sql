-- VIGIE-Coop : données fictives ajoutées aux tables bancaires.
--
-- TOUT est fictif. Ajoute, sans modifier les lignes existantes :
--   - 18 mois d'opérations ordinaires (mars 2025 à août 2026) sur les comptes
--     en francs CFA des 7 entreprises, pour que le moteur ait de quoi
--     apprendre leurs habitudes ;
--   - 9 membres particuliers avec compte, pièces et opérations jusqu'à
--     novembre 2026, dont 5 cas à détecter ;
--   - les opérations qui expliquent l'alerte « Fractionnement suspect » déjà
--     enregistrée sur Baobab Logistics.
-- Les cas suspects sont de simples opérations : aucune alerte n'est écrite
-- ici, c'est le moteur qui doit les trouver.
--
-- Rejouable : toutes les références commencent par VIG- et sont calculées,
-- pas tirées au hasard ; une seconde exécution n'ajoute rien.

create or replace function pg_temp.h(p text) returns numeric language sql immutable as
$$ select (('x' || substr(md5(p), 1, 7))::bit(28)::int)::numeric / 268435456 $$;
-- Jour ouvré du mois (jamais un dimanche).
create or replace function pg_temp.jour(m date, p text) returns date language sql immutable as
$$ select d + case when extract(dow from d) = 0 then 1 else 0 end from (select m + floor(pg_temp.h(p) * 27)::int d) x $$;

create temp table t_ops (
  compte text, reference text, jour date, heure time, sens text, montant numeric, categorie text, libelle text,
  contrepartie text, type_op text, canal text, ville text, pays text) on commit drop;

-- --- Entreprises -------------------------------------------------------------
insert into t_ops
select a.account_number, format('VIG-%s-%s-%s', a.account_number, to_char(m, 'YYYYMM'), n),
       pg_temp.jour(m::date, a.account_number || m || n || 'j'),
       time '08:15' + (floor(pg_temp.h(a.account_number || m || n || 'h') * 460) || ' minutes')::interval,
       case when n in (1, 2, 3) then 'credit' else 'debit' end,
       round((700000 + pg_temp.h(a.account_number || m || n || 'm') * 2700000) / 1000) * 1000,
       (array['customer_receipt', 'customer_receipt', 'customer_receipt', 'supplier_payment', 'payroll', 'tax'])[n],
       (array['Encaissement client', 'Encaissement client', 'Encaissement client', 'Règlement fournisseur', 'Salaires', 'Impôts et taxes'])[n],
       (array['Client Alpha', 'Client Gamma', 'Client Delta', 'Fournisseur Beta', 'Personnel', 'Direction générale des impôts'])[n],
       'virement', 'agent', c.city, null
  from public.accounts a join public.companies c on c.id = a.company_id
  cross join generate_series(date '2025-03-01', date '2026-08-01', interval '1 month') m
  cross join generate_series(1, 6) n
 where c.client_number not like 'VIG-%' and c.client_number not like 'MBR-%' and a.currency = 'XOF'
   and a.account_type in ('current', 'payroll')
   and exists (select 1 from public.transactions t where t.account_id = a.id and t.reference not like 'VIG-%');

-- Baobab Logistics : dépôts d'espèces juste sous 15 000 000 FCFA.
insert into t_ops
select a.account_number, 'VIG-BAOBAB-' || v.n, v.j::date, v.h::time, 'credit', v.m, 'cash_deposit', 'Versement espèces',
       null, 'depot', 'guichet', 'Cotonou', null
  from public.accounts a join public.companies c on c.id = a.company_id,
       (values (1, '2026-10-31', '09:10', 14600000), (2, '2026-11-03', '10:25', 14850000),
               (3, '2026-11-06', '11:40', 14400000), (4, '2026-11-09', '09:55', 14900000)) v(n, j, h, m)
 where c.legal_name = 'Baobab Logistics SARL' and a.account_type = 'current' and a.currency = 'XOF';

-- --- Membres particuliers -------------------------------------------------------
create temp table t_membres (
  n int, nom text, prenoms text, naissance date, ville text, profession text, revenu bigint, ppe boolean,
  par_mois int, mini numeric, maxi numeric, ouvert date) on commit drop;
insert into t_membres values
  (1, 'AÏZOUN',   'Pascaline', '1981-05-14', 'Cotonou',       'Commerçante de tissus',   650000, false, 10, 120000, 480000, '2025-03-03'),
  (2, 'KPATINVO', 'Séverin',   '1974-02-08', 'Cotonou',       'Collecteur de tontine',   300000, false, 20,  60000, 220000, '2025-03-03'),
  (3, 'HOUÉDANOU','Blaise',    '1988-11-23', 'Abomey-Calavi', 'Enseignant',              180000, false,  4,  40000, 170000, '2025-03-03'),
  (4, 'ASSIBA',   'Mireille',  '1993-07-30', 'Porto-Novo',    'Couturière',              110000, false,  6,  20000,  90000, '2025-03-03'),
  (5, 'YAROUBA',  'Moussa',    '1979-09-12', 'Parakou',       'Transporteur',            420000, false,  7,  90000, 400000, '2025-03-03'),
  (6, 'TCHOKPO',  'Clarisse',  '1970-12-01', 'Cotonou',       'Directrice générale d''une société d''État', 1500000, true, 5, 300000, 1400000, '2025-03-03'),
  (7, 'BIOGOU',   'Adamou',    '1985-03-19', 'Parakou',       'Éleveur',                 260000, false,  5,  50000, 260000, '2025-03-03'),
  (8, 'ZANNOU',   'Firmine',   '1996-08-05', 'Bohicon',       'Vendeuse de produits vivriers', 140000, false, 8, 15000, 110000, '2025-03-03'),
  (9, 'DOSSAVI',  'Irénée',    '2001-01-17', 'Bohicon',       'Réparateur de téléphones', 90000, false,  6,  10000,  70000, '2026-10-05');

insert into public.companies (client_number, legal_name, legal_form, city, sector, kyc_status, kyc_last_review,
                              kyc_next_review, aml_risk_level, is_pep_related, onboarding_date)
select 'VIG-P' || lpad(n::text, 3, '0'), nom || ' ' || prenoms, 'Particulier', ville, profession, 'approved', ouvert,
       ouvert + 730, case when ppe then 'high' else 'low' end, ppe, ouvert
  from t_membres on conflict (client_number) do nothing;
insert into public.vigie_membres (company_id, nom, prenoms, npi, date_naissance, profession, revenu_mensuel_declare, est_ppe)
select c.id, m.nom, m.prenoms, 'NPI-FICTIF-1' || lpad(m.n::text, 3, '0'), m.naissance, m.profession, m.revenu, m.ppe
  from t_membres m join public.companies c on c.client_number = 'VIG-P' || lpad(m.n::text, 3, '0')
on conflict (company_id) do nothing;
insert into public.accounts (company_id, account_number, account_type, label, balance, available_balance, opened_on)
select c.id, 'CPT-P' || lpad(m.n::text, 3, '0'), 'current', 'Compte courant', round(m.maxi * 3), round(m.maxi * 3), m.ouvert
  from t_membres m join public.companies c on c.client_number = 'VIG-P' || lpad(m.n::text, 3, '0')
on conflict (account_number) do nothing;
insert into public.kyc_documents (company_id, doc_type, issued_date, expiry_date, status)
select c.id, d.t,
       case when m.n = 8 and d.t like 'Just%' then null when m.n in (3, 5) and d.t like 'Pièce%' then date '2021-10-04' else m.ouvert end,
       case when m.n = 8 and d.t like 'Just%' then null when m.n in (3, 5) and d.t like 'Pièce%' then date '2026-10-04' else m.ouvert + 1825 end,
       case when m.n = 8 and d.t like 'Just%' then 'missing' when m.n in (3, 5) and d.t like 'Pièce%' then 'expired' else 'valid' end
  from t_membres m join public.companies c on c.client_number = 'VIG-P' || lpad(m.n::text, 3, '0')
  cross join (values ('Pièce d''identité'), ('Justificatif de domicile')) d(t)
 where not exists (select 1 from public.kyc_documents k where k.company_id = c.id and k.doc_type = d.t);

-- Activité ordinaire : deux dépôts pour un retrait.
insert into t_ops
select 'CPT-P' || lpad(p.n::text, 3, '0'), format('VIG-P%s-%s-%s', lpad(p.n::text, 3, '0'), to_char(m, 'YYYYMM'), k),
       pg_temp.jour(m::date, 'p' || p.n || m || k || 'j'),
       time '08:20' + (floor(pg_temp.h('p' || p.n || m || k || 'h') * 440) || ' minutes')::interval,
       case when k % 3 = 0 then 'debit' else 'credit' end,
       round((p.mini + pg_temp.h('p' || p.n || m || k || 'm') * (p.maxi - p.mini)) / 500) * 500,
       case when k % 3 = 0 then 'cash_withdrawal' else 'cash_deposit' end,
       case when k % 3 = 0 then 'Retrait espèces' else 'Versement espèces' end, null,
       case when k % 3 = 0 then 'retrait' else 'depot' end, 'guichet', p.ville, null
  from t_membres p
  cross join generate_series(date_trunc('month', p.ouvert), timestamp '2026-11-01', interval '1 month') m
  cross join generate_series(1, p.par_mois) k;
delete from t_ops o using t_membres p where o.compte = 'CPT-P' || lpad(p.n::text, 3, '0') and o.jour < p.ouvert;

-- Cas à détecter.
insert into t_ops values
  -- Enseignant, 180 000 FCFA de revenu déclaré : un dépôt de 12 millions.
  ('CPT-P003', 'VIG-CAS-3-1', '2026-11-12', '10:05', 'credit', 12000000, 'cash_deposit', 'Versement espèces', null, 'depot', 'guichet', 'Abomey-Calavi', null),
  -- Couturière : sept petits dépôts le même jour.
  ('CPT-P004', 'VIG-CAS-4-1', '2026-11-18', '08:40', 'credit', 85000, 'cash_deposit', 'Versement espèces', null, 'depot', 'guichet', 'Porto-Novo', null),
  ('CPT-P004', 'VIG-CAS-4-2', '2026-11-18', '09:15', 'credit', 88000, 'cash_deposit', 'Versement espèces', null, 'depot', 'guichet', 'Porto-Novo', null),
  ('CPT-P004', 'VIG-CAS-4-3', '2026-11-18', '10:30', 'credit', 80000, 'cash_deposit', 'Versement espèces', null, 'depot', 'guichet', 'Porto-Novo', null),
  ('CPT-P004', 'VIG-CAS-4-4', '2026-11-18', '11:20', 'credit', 87000, 'cash_deposit', 'Versement espèces', null, 'depot', 'guichet', 'Porto-Novo', null),
  ('CPT-P004', 'VIG-CAS-4-5', '2026-11-18', '13:45', 'credit', 90000, 'cash_deposit', 'Versement espèces', null, 'depot', 'guichet', 'Porto-Novo', null),
  ('CPT-P004', 'VIG-CAS-4-6', '2026-11-18', '14:50', 'credit', 86000, 'cash_deposit', 'Versement espèces', null, 'depot', 'guichet', 'Porto-Novo', null),
  ('CPT-P004', 'VIG-CAS-4-7', '2026-11-18', '15:35', 'credit', 89000, 'cash_deposit', 'Versement espèces', null, 'depot', 'guichet', 'Porto-Novo', null),
  -- Transporteur : virement vers un pays de la liste grise du GAFI.
  ('CPT-P005', 'VIG-CAS-5-1', '2026-11-20', '11:10', 'debit', 390000, 'transfer', 'Virement international', 'Société d''import (Vietnam)', 'virement', 'guichet', 'Parakou', 'Vietnam'),
  -- Personne politiquement exposée : 22 millions en espèces.
  ('CPT-P006', 'VIG-CAS-6-1', '2026-11-24', '09:30', 'credit', 22000000, 'cash_deposit', 'Versement espèces', null, 'depot', 'guichet', 'Cotonou', null),
  -- Éleveur : retrait au guichet un dimanche soir.
  ('CPT-P007', 'VIG-CAS-7-1', '2026-11-22', '19:40', 'debit', 240000, 'cash_withdrawal', 'Retrait espèces', null, 'retrait', 'guichet', 'Parakou', null);

insert into public.transactions (reference, account_id, booking_date, value_date, direction, amount, currency, category,
                                 description, counterparty_name, status)
select o.reference, a.id, o.jour, o.jour, o.sens, o.montant, 'XOF', o.categorie, o.libelle, o.contrepartie, 'booked'
  from t_ops o join public.accounts a on a.account_number = o.compte
on conflict (reference) do nothing;
insert into public.vigie_operations (transaction_id, heure, canal, type_operation, ville, compte_contrepartie, pays_contrepartie)
select t.id, o.heure, o.canal, o.type_op, o.ville, o.contrepartie, o.pays
  from t_ops o join public.transactions t on t.reference = o.reference
on conflict (transaction_id) do nothing;
