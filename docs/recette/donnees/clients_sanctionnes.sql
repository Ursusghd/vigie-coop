-- Trois membres de test dont l'identité correspond à des personnes inscrites
-- sur les listes de sanctions (ONU, et reprises par l'OFAC, l'UE et le
-- Royaume-Uni). Ils servent à voir le criblage à l'œuvre : à la prochaine
-- analyse de la base centrale par un agent de conformité, ils apparaissent
-- dans l'onglet « Listes des sanctions », correspondances à instruire.
--
-- Données de TEST : identités publiques de personnes sanctionnées, rattachées
-- à des comptes fictifs (préfixes VIG-S / CPT-S). À ne pas charger en
-- production. Rejouable : rien n'est créé deux fois.
--
-- Retrait :
--   delete from public.companies where client_number like 'VIG-S%';

drop table if exists t_sanctionnes;
create temp table t_sanctionnes (n int, nom text, prenoms text, naissance date, ville text, profession text);
insert into t_sanctionnes values
  (1, 'AG GHALI', 'Iyad', date '1958-01-01', 'Cotonou', 'Commerçant'),      -- ONU QDi.316
  (2, 'KOUFA', 'Amadou', date '1958-01-01', 'Parakou', 'Enseignant'),       -- ONU QDi.425
  (3, 'BELMOKHTAR', 'Mokhtar', date '1972-06-01', 'Porto-Novo', 'Transporteur'); -- ONU QDi.136

insert into public.companies (client_number, legal_name, legal_form, city, sector, kyc_status, kyc_last_review,
                              kyc_next_review, aml_risk_level, is_pep_related, onboarding_date)
select 'VIG-S' || lpad(n::text, 3, '0'), nom || ' ' || prenoms, 'Particulier', ville, profession, 'approved',
       date '2026-11-02', date '2028-11-02', 'low', false, date '2026-11-02'
  from t_sanctionnes on conflict (client_number) do nothing;

insert into public.vigie_membres (company_id, nom, prenoms, npi, date_naissance, profession, revenu_mensuel_declare, est_ppe)
select c.id, t.nom, t.prenoms, 'NPI-TEST-S' || lpad(t.n::text, 3, '0'), t.naissance, t.profession, 250000, false
  from t_sanctionnes t join public.companies c on c.client_number = 'VIG-S' || lpad(t.n::text, 3, '0')
on conflict (company_id) do nothing;

insert into public.accounts (company_id, account_number, account_type, label, balance, available_balance, opened_on)
select c.id, 'CPT-S' || lpad(t.n::text, 3, '0'), 'current', 'Compte courant', 500000, 500000, date '2026-11-02'
  from t_sanctionnes t join public.companies c on c.client_number = 'VIG-S' || lpad(t.n::text, 3, '0')
on conflict (account_number) do nothing;
drop table if exists t_sanctionnes;
