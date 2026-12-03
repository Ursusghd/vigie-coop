begin;
create temp table t_res (n serial, verif text, resultat text) on commit drop;
grant all on t_res to authenticated, anon;
grant usage on sequence t_res_n_seq to authenticated, anon;
do $$
declare
  v_front uuid := (select id from public.vigie_profils where identifiant = 'charmant');
  v_conf  uuid := (select id from public.vigie_profils where identifiant = 'thibaut');
  v_al uuid := (select id from public.vigie_alertes where reference = 'AL-B002');
  v_d1 uuid := (select id from public.vigie_dossiers where reference = 'DM-001');
  v_sup uuid; v_j jsonb; v_res uuid;
  v_n int; v_txt text;
begin
  perform set_config('role', 'authenticated', true);

  -- FRONT OFFICER
  perform set_config('request.jwt.claims', json_build_object('sub', v_front, 'role', 'authenticated', 'aal', 'aal2')::text, true);
  select count(*) into v_n from public.vigie_alertes;
  insert into t_res(verif, resultat) values ('front : alertes visibles (attendu 0)', v_n::text);
  select count(*) into v_n from public.vigie_dossiers;
  insert into t_res(verif, resultat) values ('front : dossiers visibles (attendu 5)', v_n::text);
  select count(*) into v_n from public.vigie_profils;
  insert into t_res(verif, resultat) values ('front : profils visibles (attendu 1, le sien)', v_n::text);
  begin perform public.vigie_agir(v_al, 'geler_avoirs', 'Geler', 'test'); v_txt := 'ACCEPTÉ (anormal)';
  exception when others then v_txt := 'refusé : ' || sqlerrm; end;
  insert into t_res(verif, resultat) values ('front : geler des avoirs', v_txt);
  begin update public.vigie_dossiers set statut = 'valide' where id = v_d1; get diagnostics v_n = row_count; v_txt := 'ACCEPTÉ, lignes=' || v_n;
  exception when others then v_txt := 'refusé : ' || sqlerrm; end;
  insert into t_res(verif, resultat) values ('front : écriture directe dans la table', v_txt);
  begin perform public.vigie_transmettre_dossier(v_d1); v_txt := 'ACCEPTÉ (anormal)';
  exception when others then v_txt := 'refusé : ' || sqlerrm; end;
  insert into t_res(verif, resultat) values ('front : transmettre DM-001 incomplet', v_txt);
  perform public.vigie_enregistrer_dossier(v_d1, '{"justificatif_domicile_vu": true, "statut": "valide", "telephone": "+229 00 00 00 01", "type_piece":"CIP","numero_piece":"CIP-FICTIF-0001","piece_identite_vue":true,"adresse":"Quartier fictif, Cotonou","profession":"Commerçante","revenu_mensuel_declare":180000,"sans_mandataire":true}');
  select statut || ', manquants=' || cardinality(public.vigie_manquants(d)) into v_txt from public.vigie_dossiers d where id = v_d1;
  insert into t_res(verif, resultat) values ('front : compléter DM-001 (statut forcé ignoré)', v_txt);
  perform public.vigie_transmettre_dossier(v_d1);
  select statut || ' par ' || transmis_par_nom into v_txt from public.vigie_dossiers where id = v_d1;
  insert into t_res(verif, resultat) values ('front : transmettre DM-001 complet', v_txt);
  begin perform public.vigie_decider_dossier(v_d1, 'valide'); v_txt := 'ACCEPTÉ (anormal)';
  exception when others then v_txt := 'refusé : ' || sqlerrm; end;
  insert into t_res(verif, resultat) values ('front : valider son propre dossier', v_txt);

  begin perform public.vigie_reseau(v_al); v_txt := 'ACCEPTÉ (anormal)';
  exception when others then v_txt := 'refusé : ' || sqlerrm; end;
  insert into t_res(verif, resultat) values ('front : lire un réseau de comptes', v_txt);

  -- AGENT DE CONFORMITÉ
  perform set_config('request.jwt.claims', json_build_object('sub', v_conf, 'role', 'authenticated', 'aal', 'aal2')::text, true);
  select count(*) into v_n from public.vigie_alertes;
  insert into t_res(verif, resultat) values ('conformité : alertes visibles (attendu 10)', v_n::text);
  select count(*) into v_n from public.vigie_dossiers;
  insert into t_res(verif, resultat) values ('conformité : dossiers visibles (attendu 2, transmis)', v_n::text);
  perform public.vigie_ouvrir_alerte(v_al);
  perform public.vigie_agir(v_al, 'prendre_en_charge', 'Prendre en charge', 'Schéma de collecte caractérisé');
  select 'lue par ' || lue_par_nom || ', prise en charge par ' || prise_en_charge_nom into v_txt from public.vigie_alertes where id = v_al;
  insert into t_res(verif, resultat) values ('conformité : ouvrir et prendre en charge AL-B002', v_txt);
  begin perform public.vigie_agir(v_al, 'prendre_en_charge', 'Prendre en charge', 'bis'); v_txt := 'ACCEPTÉ (anormal)';
  exception when others then v_txt := 'refusé : ' || sqlerrm; end;
  insert into t_res(verif, resultat) values ('conformité : même disposition une 2e fois', v_txt);
  begin perform public.vigie_enregistrer_dossier(v_d1, '{"telephone":"x"}'); v_txt := 'ACCEPTÉ (anormal)';
  exception when others then v_txt := 'refusé : ' || sqlerrm; end;
  insert into t_res(verif, resultat) values ('conformité : modifier un dossier', v_txt);
  perform public.vigie_decider_dossier(v_d1, 'renvoye', 'Justificatif illisible');
  select statut || ' par ' || decide_par_nom || ' : ' || motif_renvoi into v_txt from public.vigie_dossiers where id = v_d1;
  insert into t_res(verif, resultat) values ('conformité : renvoyer DM-001', v_txt);
  begin delete from public.vigie_journal; get diagnostics v_n = row_count; v_txt := 'ACCEPTÉ, lignes=' || v_n;
  exception when others then v_txt := 'refusé : ' || sqlerrm; end;
  insert into t_res(verif, resultat) values ('conformité : effacer le journal', v_txt);
  select count(*) into v_n from public.vigie_journal;
  insert into t_res(verif, resultat) values ('conformité : lignes du journal visibles (attendu 0)', v_n::text);
  begin perform public.vigie_lire_journal(); v_txt := 'ACCEPTÉ (anormal)';
  exception when others then v_txt := 'refusé : ' || sqlerrm; end;
  insert into t_res(verif, resultat) values ('conformité : lire le journal', v_txt);
  perform public.vigie_tracer('thibaut', 'import_core_banking', 'lot:essai', 'fichier.csv', 'poste');
  begin perform public.vigie_tracer('ursus', 'connexion', 'session', '', 'poste'); v_txt := 'ACCEPTÉ (anormal)';
  exception when others then v_txt := 'refusé : ' || sqlerrm; end;
  insert into t_res(verif, resultat) values ('conformité : inscrire un acte au nom d''un autre', v_txt);

  begin select count(*) into v_n from public.vigie_reseaux; v_txt := 'lecture possible (anormal)';
  exception when others then v_txt := 'refusé : ' || sqlerrm; end;
  insert into t_res(verif, resultat) values ('conformité : lecture directe de la table des réseaux', v_txt);
  v_txt := (select account_number from public.accounts where account_number = 'CPT-P010');
  perform public.vigie_deposer_alertes(jsonb_build_array(jsonb_build_object('compte', v_txt, 'gravite', 'critique',
    'categorie', 'essai', 'motifs', jsonb_build_array('essai'), 'montant', 1, 'reseau', '{"noeuds": [], "liens": []}'::jsonb)));
  select id into v_res from public.vigie_alertes where comptes = v_txt and source = 'moteur';
  insert into t_res(verif, resultat) values ('conformité : graphe déposé puis relu', (public.vigie_reseau(v_res) - 'etabliLe')::text);
  perform public.vigie_deposer_alertes(jsonb_build_array(jsonb_build_object('compte', v_txt, 'gravite', 'critique',
    'categorie', 'essai', 'motifs', jsonb_build_array('essai'), 'montant', 1)));
  insert into t_res(verif, resultat) values ('dépôt d''un ancien poste : graphe gardé (attendu true)', (public.vigie_reseau(v_res) is not null)::text);
  perform public.vigie_deposer_alertes(jsonb_build_array(jsonb_build_object('compte', v_txt, 'gravite', 'critique',
    'categorie', 'essai', 'motifs', jsonb_build_array('essai'), 'montant', 1, 'reseau', null)));
  insert into t_res(verif, resultat) values ('réseau disparu : graphe retiré (attendu true)', (public.vigie_reseau(v_res) is null)::text);

  -- SUPERADMIN (compte créé pour l'essai, annulé avec le reste)
  perform set_config('role', 'postgres', true);
  v_sup := public.vigie_admin_creer_compte('essai.superadmin', 'Essai Superadmin', 'superadmin', 'Siège', 'motdepasse-essai');
  perform set_config('role', 'authenticated', true);
  perform set_config('request.jwt.claims', json_build_object('sub', v_sup, 'role', 'authenticated', 'aal', 'aal1')::text, true);
  begin perform public.vigie_lire_journal(); v_txt := 'ACCEPTÉ (anormal)';
  exception when others then v_txt := 'refusé : ' || sqlerrm; end;
  insert into t_res(verif, resultat) values ('superadmin sans code à 6 chiffres : lire le journal', v_txt);
  perform set_config('request.jwt.claims', json_build_object('sub', v_sup, 'role', 'authenticated', 'aal', 'aal2')::text, true);
  v_j := public.vigie_lire_journal(p_limite => 3);
  insert into t_res(verif, resultat) values ('superadmin : première page (attendu 3 lignes)', jsonb_array_length(v_j -> 'lignes') || ' sur ' || (v_j ->> 'total'));
  select count(*) into v_n from jsonb_array_elements(v_j -> 'types') t
   where t #>> '{}' in ('dossier_transmis', 'disposition', 'alerte_consultee', 'import_core_banking', 'compte_enregistre', 'journal_consulte');
  insert into t_res(verif, resultat) values ('superadmin : types d''actes attendus présents (attendu 6)', v_n::text);
  v_j := public.vigie_lire_journal(p_type => 'import_core_banking', p_texte => 'FICHIER.csv');
  insert into t_res(verif, resultat) values ('superadmin : recherche filtrée (attendu 1, poste)', (v_j ->> 'total') || ', ' || (v_j #>> '{lignes,0,detail,origine}'));
  select count(*) into v_n from (
    select id from public.vigie_alertes union all select id from public.vigie_dossiers) x;
  insert into t_res(verif, resultat) values ('superadmin : alertes et dossiers visibles (attendu 0)', v_n::text);
  select count(*) into v_n from public.companies;
  insert into t_res(verif, resultat) values ('superadmin : clients visibles (attendu 0)', v_n::text);
  begin perform public.vigie_agir(v_al, 'geler_avoirs', 'Geler', 'test'); v_txt := 'ACCEPTÉ (anormal)';
  exception when others then v_txt := 'refusé : ' || sqlerrm; end;
  insert into t_res(verif, resultat) values ('superadmin : geler des avoirs', v_txt);
  begin perform public.vigie_reseau(v_al); v_txt := 'ACCEPTÉ (anormal)';
  exception when others then v_txt := 'refusé : ' || sqlerrm; end;
  insert into t_res(verif, resultat) values ('superadmin : lire un réseau de comptes', v_txt);
  begin delete from public.vigie_journal; get diagnostics v_n = row_count; v_txt := 'ACCEPTÉ, lignes=' || v_n;
  exception when others then v_txt := 'refusé : ' || sqlerrm; end;
  insert into t_res(verif, resultat) values ('superadmin : effacer le journal', v_txt);

  -- VISITEUR NON CONNECTÉ
  perform set_config('role', 'anon', true);
  perform set_config('request.jwt.claims', '{"role":"anon"}', true);
  begin select count(*) into v_n from public.vigie_alertes; v_txt := 'lecture possible, lignes=' || v_n;
  exception when others then v_txt := 'refusé : ' || sqlerrm; end;
  insert into t_res(verif, resultat) values ('non connecté : lire les alertes', v_txt);
  perform set_config('role', 'postgres', true);
end $$;
select verif, resultat from t_res order by n;
rollback;
