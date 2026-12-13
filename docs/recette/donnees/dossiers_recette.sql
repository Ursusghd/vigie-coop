-- Dossiers d'ouverture de recette (base centrale de TEST uniquement).
-- À jouer après les scripts de central/README.md. Rejouable.
-- Puis : compléter et transmettre (front), valider (conformité) ; la
-- validation crée le client, comparé aux listes PPE officielles.

-- PPE Togo, nom exact
insert into public.vigie_dossiers (reference, agence, statut, nom, prenoms, date_naissance, npi)
select 'DM-RC-01', 'Agence Dantokpa', 'a_completer', 'GNASSINGBE', 'Faure Essozimna', '1966-06-06', null
where not exists (select 1 from public.vigie_dossiers where reference = 'DM-RC-01');

-- PPE Togo, nom mal écrit (lettre manquante)
insert into public.vigie_dossiers (reference, agence, statut, nom, prenoms, date_naissance, npi)
select 'DM-RC-02', 'Agence Dantokpa', 'a_completer', 'GNASSIGBE', 'Faure', null, null
where not exists (select 1 from public.vigie_dossiers where reference = 'DM-RC-02');

-- PPE Bénin, deux fautes
insert into public.vigie_dossiers (reference, agence, statut, nom, prenoms, date_naissance, npi)
select 'DM-RC-03', 'Agence Dantokpa', 'a_completer', 'TALLON', 'Patrise', '1958-05-01', null
where not exists (select 1 from public.vigie_dossiers where reference = 'DM-RC-03');

-- PPE Bénin, y au lieu de i
insert into public.vigie_dossiers (reference, agence, statut, nom, prenoms, date_naissance, npi)
select 'DM-RC-04', 'Agence Dantokpa', 'a_completer', 'WADAGNY', 'Romuald', null, null
where not exists (select 1 from public.vigie_dossiers where reference = 'DM-RC-04');

-- membre de famille d'une PPE (épouse)
insert into public.vigie_dossiers (reference, agence, statut, nom, prenoms, date_naissance, npi)
select 'DM-RC-05', 'Agence Dantokpa', 'a_completer', 'TALON', 'Claudine', null, null
where not exists (select 1 from public.vigie_dossiers where reference = 'DM-RC-05');

-- ancienne PPE Sénégal (ancien titulaire)
insert into public.vigie_dossiers (reference, agence, statut, nom, prenoms, date_naissance, npi)
select 'DM-RC-06', 'Agence Dantokpa', 'a_completer', 'SALL', 'Macky', '1961-12-11', null
where not exists (select 1 from public.vigie_dossiers where reference = 'DM-RC-06');

-- membre ordinaire, aucune correspondance attendue
insert into public.vigie_dossiers (reference, agence, statut, nom, prenoms, date_naissance, npi)
select 'DM-RC-07', 'Agence Dantokpa', 'a_completer', 'HOUNKANRIN', 'Bienvenu', '1990-04-04', null
where not exists (select 1 from public.vigie_dossiers where reference = 'DM-RC-07');

-- membre ordinaire, aucune correspondance attendue
insert into public.vigie_dossiers (reference, agence, statut, nom, prenoms, date_naissance, npi)
select 'DM-RC-08', 'Agence Dantokpa', 'a_completer', 'SEGLA', 'Ornella', '1995-09-19', null
where not exists (select 1 from public.vigie_dossiers where reference = 'DM-RC-08');

