-- VIGIE-Coop : liaison avec les tables bancaires de la base centrale
-- (companies, accounts, transactions, aml_alerts, kyc_documents...).
--
-- À exécuter après schema.sql. Rejouable. Aucune colonne ni ligne des tables
-- bancaires n'est modifiée par ce script : il ajoute des tables vigie_*, des
-- fonctions, et une règle d'accès restrictive par table bancaire.

-- ---------------------------------------------------------------------------
-- 1. Compléments aux tables bancaires
-- ---------------------------------------------------------------------------

-- Un membre particulier est une ligne de companies (legal_form « Particulier »,
-- pour que comptes et opérations s'y rattachent comme aux entreprises), plus
-- cette fiche, qui porte ce qu'une entreprise n'a pas.
create table if not exists public.vigie_membres (
  company_id              bigint primary key references public.companies (id) on delete cascade,
  nom                     text not null,
  prenoms                 text not null,
  npi                     text unique,
  date_naissance          date,
  profession              text,
  revenu_mensuel_declare  bigint,
  est_ppe                 boolean not null default false
);

-- Ce que le moteur de détection exploite et que transactions ne porte pas.
-- Une opération sans ligne ici est lue comme un virement sans heure connue.
create table if not exists public.vigie_operations (
  transaction_id       bigint primary key references public.transactions (id) on delete cascade,
  heure                time not null,
  canal                text not null check (canal in ('guichet', 'mobile', 'agent')),
  type_operation       text not null check (type_operation in ('depot', 'retrait', 'virement')),
  ville                text,
  compte_contrepartie  text,
  pays_contrepartie    text
);

alter table public.vigie_alertes add column if not exists company_id bigint references public.companies (id) on delete cascade;
-- 'base' : alerte de aml_alerts ; 'moteur' : détectée par le poste de travail.
alter table public.vigie_alertes add column if not exists source text not null default 'demo';
alter table public.vigie_alertes drop constraint if exists vigie_alertes_source;
alter table public.vigie_alertes add constraint vigie_alertes_source check (source in ('demo', 'base', 'moteur'));
-- Évite de déposer deux fois la même alerte.
alter table public.vigie_alertes add column if not exists cle_source text;
create unique index if not exists vigie_alertes_cle_source on public.vigie_alertes (cle_source);
create sequence if not exists public.vigie_alertes_moteur_seq;
revoke all on sequence public.vigie_alertes_moteur_seq from anon, authenticated;

-- Graphe du réseau de comptes joint à une alerte du moteur, pour le téléphone
-- (le poste, lui, le recalcule). À part de vigie_alertes : la file, relue
-- toutes les 20 secondes, reste légère et ne nomme pas les contreparties.
create table if not exists public.vigie_reseaux (
  alerte_id  uuid primary key references public.vigie_alertes (id) on delete cascade,
  graphe     jsonb not null,
  etabli_le  timestamptz not null default now()
);

alter table public.vigie_dossiers add column if not exists company_id bigint references public.companies (id) on delete set null;

-- ---------------------------------------------------------------------------
-- 2. Accès : les tables bancaires passent aux mêmes règles que les alertes
-- ---------------------------------------------------------------------------

alter table public.vigie_membres enable row level security;
alter table public.vigie_operations enable row level security;
alter table public.vigie_reseaux enable row level security;
revoke all on public.vigie_membres, public.vigie_operations, public.vigie_reseaux from anon, authenticated;

-- Leurs règles d'origine laissent lire tout compte connecté, même sans second
-- facteur. Une règle RESTRICTIVE s'y ajoute (les deux doivent être vraies) :
-- double authentification et rôle conformité. Le front officer, lui, ne passe
-- que par les fonctions ci-dessous, qui ne renvoient que l'utile.
do $$
declare t text;
begin
  foreach t in array array[
    'account_mandates', 'accounts', 'aml_alerts', 'beneficial_owners', 'beneficiaries', 'branches',
    'client_interactions', 'collaterals', 'companies', 'company_contacts', 'corporate_cards',
    'credit_facilities', 'employees', 'fee_schedules', 'fx_deals', 'fx_rates', 'kyc_documents',
    'loan_schedules', 'loans', 'payment_orders', 'trade_finance_instruments', 'transactions']
  loop
    execute format('drop policy if exists vigie_restriction on public.%I', t);
    execute format('create policy vigie_restriction on public.%I as restrictive for all to anon, authenticated
                    using ((select public.vigie_aal2()) and (select public.vigie_role()) = ''conformite'')', t);
  end loop;
end $$;

-- ---------------------------------------------------------------------------
-- 3. Alertes : aml_alerts alimente la file commune
-- ---------------------------------------------------------------------------

create or replace function public.vigie__reprendre_alerte(a public.aml_alerts)
returns void
language plpgsql security definer set search_path = ''
as $$
declare
  c public.companies;
  t public.transactions;
  v_agent text;
begin
  select * into c from public.companies where id = a.company_id;
  if not found or a.status like 'closed%' then return; end if;
  select * into t from public.transactions where id = a.transaction_id;
  select e.first_name || ' ' || e.last_name into v_agent from public.employees e where e.id = a.assigned_to;
  insert into public.vigie_alertes
    (reference, gravite, categorie, recue_le, client, comptes, motifs, montant, fondement,
     prise_en_charge_nom, prise_en_charge_le, company_id, source, cle_source)
  values (
    'AL-B' || lpad(a.id::text, 3, '0'),
    case a.severity when 'critical' then 'critique' when 'high' then 'elevee' else 'moderee' end,
    lower(coalesce(a.alert_type, 'alerte')), a.created_at, c.legal_name,
    coalesce((select string_agg(x.account_number, ' · ' order by x.id) from public.accounts x where x.company_id = c.id), ''),
    array_remove(array[a.description,
      case when t.id is not null then 'Opération ' || t.reference || ' du ' || to_char(t.booking_date, 'DD/MM/YYYY') end], null),
    case when t.currency = 'XOF' then round(t.amount)::bigint else 0 end,
    'Alerte enregistrée dans le système central (' || coalesce(a.alert_type, 'sans type') || ').',
    case when a.status in ('under_review', 'escalated') then v_agent end,
    case when a.status in ('under_review', 'escalated') and v_agent is not null then a.created_at end,
    c.id, 'base', 'base:' || a.id)
  on conflict (cle_source) do nothing;
end
$$;

create or replace function public.vigie__sur_aml_alerte()
returns trigger
language plpgsql security definer set search_path = ''
as $$
begin
  perform public.vigie__reprendre_alerte(new);
  return new;
end
$$;
drop trigger if exists vigie_reprise on public.aml_alerts;
create trigger vigie_reprise after insert on public.aml_alerts
  for each row execute function public.vigie__sur_aml_alerte();

select public.vigie__reprendre_alerte(a) from public.aml_alerts a;

-- ---------------------------------------------------------------------------
-- 4. Dossier validé : le membre devient un client, avec un compte
-- ---------------------------------------------------------------------------

create or replace function public.vigie__ouvrir_client()
returns trigger
language plpgsql security definer set search_path = ''
as $$
declare
  v_id bigint;
  v_numero text := 'MBR-' || new.reference;
begin
  if new.statut <> 'valide' or old.statut = 'valide' or new.company_id is not null then
    return new;
  end if;
  insert into public.companies (client_number, legal_name, legal_form, city, address, phone, sector,
                                kyc_status, kyc_last_review, kyc_next_review, aml_risk_level, onboarding_date)
  values (v_numero, new.nom || ' ' || new.prenoms, 'Particulier', replace(new.agence, 'Agence ', ''), new.adresse,
          new.telephone, new.profession, 'approved', current_date, current_date + 365, 'low', current_date)
  returning id into v_id;
  insert into public.vigie_membres (company_id, nom, prenoms, npi, date_naissance, profession, revenu_mensuel_declare)
  values (v_id, new.nom, new.prenoms, new.npi, new.date_naissance, new.profession, new.revenu_mensuel_declare);
  insert into public.accounts (company_id, account_number, account_type, label)
  values (v_id, 'CPT-' || new.reference, 'current', 'Compte courant');
  insert into public.kyc_documents (company_id, doc_type, issued_date, expiry_date, status)
  values (v_id, 'Pièce d''identité', current_date, current_date + 1825, 'valid'),
         (v_id, 'Justificatif de domicile', current_date, current_date + 365, 'valid');
  new.company_id := v_id;
  return new;
end
$$;
drop trigger if exists vigie_ouverture on public.vigie_dossiers;
create trigger vigie_ouverture before update on public.vigie_dossiers
  for each row execute function public.vigie__ouvrir_client();

-- ---------------------------------------------------------------------------
-- 5. Fonctions appelées par les applications
-- ---------------------------------------------------------------------------

-- Statut PPE affiché pour un client. ppe.sql la redéfinit pour suivre la
-- décision de la conformité quand il y en a une.
create or replace function public.vigie__client_ppe(p_client bigint)
returns boolean
language sql stable security definer set search_path = ''
as $$
  select coalesce(m.est_ppe, false) or coalesce(c.is_pep_related, false)
         or exists (select 1 from public.beneficial_owners b where b.company_id = c.id and b.is_pep)
    from public.companies c left join public.vigie_membres m on m.company_id = c.id
   where c.id = p_client
$$;
revoke all on function public.vigie__client_ppe(bigint) from public, anon, authenticated;

create or replace function public.vigie_liste_clients()
returns jsonb
language plpgsql security definer set search_path = ''
as $$
begin
  perform public.vigie__exiger_role('conformite');
  return coalesce((
    select jsonb_agg(jsonb_build_object(
        'id', c.id, 'numero', c.client_number, 'nom', c.legal_name,
        'particulier', m.company_id is not null, 'ville', c.city,
        'activite', coalesce(m.profession, c.sector), 'risque', c.aml_risk_level,
        'ppe', public.vigie__client_ppe(c.id),
        'comptes', (select count(*) from public.accounts a where a.company_id = c.id),
        'alertes', (select count(*) from public.vigie_alertes v where v.company_id = c.id))
      order by c.legal_name)
    from public.companies c left join public.vigie_membres m on m.company_id = c.id), '[]'::jsonb);
end
$$;

-- Fiche complète d'un client ; la consultation est inscrite au journal.
create or replace function public.vigie_client(p_client bigint)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils := public.vigie__exiger_role('conformite');
  c public.companies;
  m public.vigie_membres;
begin
  select * into c from public.companies where id = p_client;
  if not found then
    raise exception 'Client introuvable.' using errcode = 'P0002';
  end if;
  select * into m from public.vigie_membres where company_id = p_client;
  perform public.vigie__journaliser(v_profil, 'client_consulte', c.client_number);
  return jsonb_build_object(
    'id', c.id, 'numero', c.client_number, 'nom', c.legal_name, 'particulier', m.company_id is not null,
    'nomFamille', m.nom, 'prenoms', m.prenoms, 'npi', m.npi, 'dateNaissance', m.date_naissance,
    'revenuMensuel', m.revenu_mensuel_declare,
    'activite', coalesce(m.profession, c.sector), 'formeJuridique', c.legal_form, 'rccm', c.registration_number,
    'chiffreAffaires', c.annual_revenue, 'ville', c.city, 'adresse', c.address, 'telephone', c.phone,
    'entree', c.onboarding_date, 'risque', c.aml_risk_level, 'kyc', c.kyc_status,
    'ppe', public.vigie__client_ppe(c.id),
    'comptes', coalesce((select jsonb_agg(jsonb_build_object(
        'numero', a.account_number, 'libelle', a.label, 'devise', a.currency, 'solde', a.balance,
        'ouvert', a.opened_on, 'statut', a.status) order by a.id)
      from public.accounts a where a.company_id = c.id), '[]'::jsonb),
    'operations', coalesce((select jsonb_agg(o.j order by o.d desc, o.h desc nulls last, o.id desc) from (
        select t.id, t.booking_date d, x.heure h, jsonb_build_object(
          'reference', t.reference, 'compte', a.account_number, 'date', t.booking_date, 'heure', to_char(x.heure, 'HH24:MI'),
          'sens', t.direction, 'montant', t.amount, 'devise', t.currency, 'type', x.type_operation, 'canal', x.canal,
          'libelle', t.description, 'contrepartie', t.counterparty_name, 'pays', x.pays_contrepartie) j
        from public.transactions t join public.accounts a on a.id = t.account_id
        left join public.vigie_operations x on x.transaction_id = t.id
        where a.company_id = c.id and t.status <> 'reversed'
        order by t.booking_date desc, x.heure desc nulls last, t.id desc limit 30) o), '[]'::jsonb),
    'beneficiaires', coalesce((select jsonb_agg(jsonb_build_object(
        'nom', b.full_name, 'nationalite', b.nationality, 'part', b.ownership_pct, 'ppe', b.is_pep) order by b.ownership_pct desc)
      from public.beneficial_owners b where b.company_id = c.id), '[]'::jsonb),
    'mandataires', coalesce((select jsonb_agg(distinct jsonb_build_object(
        'nom', k.last_name || ' ' || k.first_name, 'fonction', k.position, 'compte', a.account_number))
      from public.account_mandates d join public.accounts a on a.id = d.account_id
      join public.company_contacts k on k.id = d.contact_id where a.company_id = c.id), '[]'::jsonb),
    'pieces', coalesce((select jsonb_agg(jsonb_build_object(
        'type', k.doc_type, 'statut', k.status, 'expire', k.expiry_date) order by k.doc_type)
      from public.kyc_documents k where k.company_id = c.id), '[]'::jsonb),
    'alertes', coalesce((select jsonb_agg(jsonb_build_object(
        'id', v.id, 'reference', v.reference, 'gravite', v.gravite, 'categorie', v.categorie) order by v.recue_le desc)
      from public.vigie_alertes v where v.company_id = c.id), '[]'::jsonb));
end
$$;

-- Front officer : pièces des clients. Ni alerte, ni opération, ni niveau de
-- risque : il ne doit pas pouvoir déduire un soupçon (art. 25).
create or replace function public.vigie_pieces()
returns jsonb
language plpgsql security definer set search_path = ''
as $$
begin
  perform public.vigie__exiger_role('front');
  return coalesce((
    select jsonb_agg(jsonb_build_object(
        'id', k.id, 'client', c.legal_name, 'numero', c.client_number, 'type', k.doc_type,
        'emise', k.issued_date, 'expire', k.expiry_date,
        'statut', case when k.status = 'valid' and k.expiry_date < current_date then 'expired' else k.status end)
      order by c.legal_name, k.doc_type)
    from public.kyc_documents k join public.companies c on c.id = k.company_id
    where c.status <> 'closed'), '[]'::jsonb);
end
$$;

create or replace function public.vigie_renouveler_piece(p_piece bigint, p_emise date, p_expire date)
returns void
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils := public.vigie__exiger_role('front');
  v_objet text;
begin
  if p_emise is null or p_expire is null or p_emise > current_date or p_expire <= current_date or p_expire <= p_emise then
    raise exception 'Dates invalides : la pièce doit être déjà émise et encore valable.' using errcode = '22023';
  end if;
  update public.kyc_documents k
     set issued_date = p_emise, expiry_date = p_expire, status = 'valid'
    from public.companies c
   where k.id = p_piece and c.id = k.company_id and (k.status <> 'valid' or k.expiry_date < current_date)
  returning c.client_number || ' : ' || k.doc_type into v_objet;
  if v_objet is null then
    raise exception 'Pièce introuvable, ou déjà à jour.' using errcode = 'P0002';
  end if;
  perform public.vigie__journaliser(v_profil, 'piece_renouvelee', v_objet,
    jsonb_build_object('emise', p_emise, 'expire', p_expire));
end
$$;

-- Moteur de détection du poste : un dossier par compte en francs CFA. La date
-- d'ouverture envoyée est le début de l'historique disponible quand le compte
-- est plus ancien : le moteur apprend sur les mois 4 à 18 de ce qu'il reçoit.
create or replace function public.vigie_export_moteur()
returns jsonb
language plpgsql security definer set search_path = ''
as $$
begin
  perform public.vigie__exiger_role('conformite');
  return jsonb_build_object(
    'clients', coalesce((select jsonb_agg(jsonb_build_object(
        'compte', a.account_number, 'nom', coalesce(m.nom, c.legal_name), 'prenoms', coalesce(m.prenoms, ''),
        'morale', m.company_id is null, 'ouverture', greatest(a.opened_on, h.debut), 'ville', c.city,
        'profession', m.profession, 'activite', c.sector, 'revenu', m.revenu_mensuel_declare,
        'identifiant', coalesce(m.npi, c.registration_number), 'naissance', m.date_naissance) order by a.id)
      from public.accounts a join public.companies c on c.id = a.company_id
      left join public.vigie_membres m on m.company_id = c.id
      left join lateral (select min(t.booking_date) debut from public.transactions t where t.account_id = a.id) h on true
      where a.currency = 'XOF' and a.account_type in ('current', 'savings', 'payroll')), '[]'::jsonb),
    'operations', coalesce((select jsonb_agg(jsonb_build_object(
        'reference', t.reference, 'compte', a.account_number,
        'horodatage', t.booking_date::text || 'T' || coalesce(x.heure, time '10:00')::text,
        'canal', coalesce(x.canal, 'agent'), 'type', coalesce(x.type_operation, 'virement'), 'sens', t.direction, 'montant', t.amount,
        'ville', x.ville, 'contrepartie', coalesce(x.compte_contrepartie, t.counterparty_iban, t.counterparty_name),
        'pays', x.pays_contrepartie) order by t.id)
      from public.transactions t join public.accounts a on a.id = t.account_id
      left join public.vigie_operations x on x.transaction_id = t.id
      where t.currency = 'XOF' and a.currency = 'XOF' and a.account_type in ('current', 'savings', 'payroll')
        and t.status = 'booked' and t.amount > 0), '[]'::jsonb),
    -- Procurations en cours (règle I02). Une personne se reconnaît à sa pièce
    -- d'identité : deux fiches de contact au même numéro sont une seule
    -- personne, même rattachées à deux clients différents.
    'mandats', coalesce((select jsonb_agg(jsonb_build_object(
        'compte', a.account_number,
        'personne', coalesce(nullif(btrim(k.id_document_number), ''), upper(btrim(k.last_name) || ' ' || btrim(k.first_name))),
        'nom', upper(btrim(k.last_name)) || ' ' || btrim(k.first_name)) order by a.id, k.id)
      from public.account_mandates d join public.accounts a on a.id = d.account_id
      join public.company_contacts k on k.id = d.contact_id
      where a.currency = 'XOF' and d.signature_type <> 'view_only'
        and (d.valid_to is null or d.valid_to >= current_date)), '[]'::jsonb));
end
$$;

-- Dépôt des alertes du moteur : une alerte par compte, dont les motifs se
-- complètent d'une analyse à l'autre. Nom et comptes du client viennent de la
-- base, jamais de l'appelant.
create or replace function public.vigie_deposer_alertes(p_alertes jsonb)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
declare
  v_profil public.vigie_profils := public.vigie__exiger_role('conformite');
  e jsonb;
  a public.accounts;
  c public.companies;
  v_motifs text[];
  v_existe uuid;
  v_nouvelles int := 0;
  v_completees int := 0;
begin
  if jsonb_typeof(p_alertes) <> 'array' or jsonb_array_length(p_alertes) > 500 then
    raise exception 'Lot d''alertes invalide.' using errcode = '22023';
  end if;
  for e in select value from jsonb_array_elements(p_alertes) loop
    select * into a from public.accounts where account_number = e ->> 'compte';
    continue when not found;
    select * into c from public.companies where id = a.company_id;
    select coalesce(array_agg(left(x, 500)), '{}') into v_motifs
      from (select value x from jsonb_array_elements_text(e -> 'motifs') limit 20) s;
    continue when cardinality(v_motifs) = 0;
    select id into v_existe from public.vigie_alertes where cle_source = 'moteur:' || a.account_number for update;
    if v_existe is null then
      insert into public.vigie_alertes (reference, gravite, categorie, client, comptes, motifs, montant, fondement,
                                        company_id, source, cle_source)
      values ('AL-M' || lpad(nextval('public.vigie_alertes_moteur_seq')::text, 3, '0'),
              e ->> 'gravite', left(e ->> 'categorie', 60), c.legal_name, a.account_number, v_motifs,
              coalesce((e ->> 'montant')::numeric, 0)::bigint, left(coalesce(e ->> 'fondement', ''), 600),
              c.id, 'moteur', 'moteur:' || a.account_number)
      on conflict (cle_source) do nothing;
      if found then v_nouvelles := v_nouvelles + 1; end if;
    else
      update public.vigie_alertes
         set motifs = v_motifs, montant = coalesce((e ->> 'montant')::numeric, 0)::bigint,
             gravite = e ->> 'gravite', categorie = left(e ->> 'categorie', 60),
             fondement = left(coalesce(e ->> 'fondement', ''), 600)
       where id = v_existe and motifs is distinct from v_motifs;
      if found then v_completees := v_completees + 1; end if;
    end if;
    -- Clé absente : poste d'une version antérieure, le graphe connu est gardé.
    if e ? 'reseau' then
      select id into v_existe from public.vigie_alertes where cle_source = 'moteur:' || a.account_number;
      if jsonb_typeof(e -> 'reseau') = 'object' and octet_length((e -> 'reseau')::text) <= 200000 then
        insert into public.vigie_reseaux as r (alerte_id, graphe) values (v_existe, e -> 'reseau')
        on conflict (alerte_id) do update set graphe = excluded.graphe, etabli_le = now()
         where r.graphe is distinct from excluded.graphe;
      else
        delete from public.vigie_reseaux where alerte_id = v_existe;
      end if;
    end if;
  end loop;
  perform public.vigie__journaliser(v_profil, 'analyse_operations', 'moteur de détection',
    jsonb_build_object('nouvelles', v_nouvelles, 'completees', v_completees));
  return jsonb_build_object('nouvelles', v_nouvelles, 'completees', v_completees);
end
$$;

-- Graphe joint à une alerte, ou null. L'ouverture de l'alerte est déjà
-- inscrite au journal par vigie_ouvrir_alerte.
create or replace function public.vigie_reseau(p_alerte uuid)
returns jsonb
language plpgsql security definer set search_path = ''
as $$
begin
  perform public.vigie__exiger_role('conformite');
  return (select r.graphe || jsonb_build_object('etabliLe', r.etabli_le) from public.vigie_reseaux r where r.alerte_id = p_alerte);
end
$$;

-- Numéros de compte connus de la base centrale. Le poste rejette à l'import
-- une opération sur un compte absent : vigie_deposer_alertes ignorerait son
-- alerte, qui resterait invisible des autres postes et des téléphones.
create or replace function public.vigie_comptes_connus()
returns jsonb
language plpgsql security definer set search_path = ''
as $$
begin
  perform public.vigie__exiger_role('conformite');
  return coalesce((select jsonb_agg(a.account_number order by a.account_number) from public.accounts a), '[]'::jsonb);
end
$$;

revoke all on function
  public.vigie__reprendre_alerte(public.aml_alerts), public.vigie__sur_aml_alerte(), public.vigie__ouvrir_client(),
  public.vigie_liste_clients(), public.vigie_client(bigint), public.vigie_pieces(),
  public.vigie_renouveler_piece(bigint, date, date), public.vigie_export_moteur(), public.vigie_deposer_alertes(jsonb),
  public.vigie_reseau(uuid), public.vigie_comptes_connus()
from public, anon, authenticated;
grant execute on function
  public.vigie_liste_clients(), public.vigie_client(bigint), public.vigie_pieces(),
  public.vigie_renouveler_piece(bigint, date, date), public.vigie_export_moteur(), public.vigie_deposer_alertes(jsonb),
  public.vigie_reseau(uuid), public.vigie_comptes_connus()
to authenticated;

notify pgrst, 'reload schema';
