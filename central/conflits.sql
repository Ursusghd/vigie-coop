-- Après schema.sql et ppe.sql, avant la mise à jour des clients.
begin;
create or replace function public.vigie_saisir_dossier(
  p_dossier uuid, p_champs jsonb, p_version timestamptz,
  p_decision timestamptz, p_transmettre boolean
) returns void language plpgsql security definer set search_path = ''
as $$
declare
  v public.vigie_dossiers;
begin
  perform public.vigie__exiger_role('front');
  select * into v from public.vigie_dossiers where id = p_dossier for update;
  if not found then
    raise exception 'Dossier introuvable.' using errcode = 'P0002';
  end if;
  if v.modifie_le is distinct from p_version or v.decide_le is distinct from p_decision
      or v.statut not in ('a_completer','renvoye') then
    raise exception 'Conflit de version. Rouvrez le dossier et comparez les deux saisies.';
  end if;
  perform public.vigie_enregistrer_dossier(p_dossier,p_champs);
  if p_transmettre then
    perform public.vigie_transmettre_dossier(p_dossier);
  end if;
end;
$$;
revoke all on function public.vigie_saisir_dossier(uuid,jsonb,timestamptz,timestamptz,boolean) from public, anon;
grant execute on function public.vigie_saisir_dossier(uuid,jsonb,timestamptz,timestamptz,boolean) to authenticated;
notify pgrst, 'reload schema';
commit;
