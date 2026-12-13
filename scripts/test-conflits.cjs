// Exécution isolée avec @electric-sql/pglite. Seul auth est simulé.
const { PGlite } = require("@electric-sql/pglite");
const {readFileSync} = require("node:fs");
const assert = require("node:assert/strict");
const lire = fichier => readFileSync(__dirname+"/../central/"+fichier+".sql","utf8");
async function verifier() {
  const db = new PGlite();
  try {
    await db.exec(`
      create role authenticated;
      create role anon;
      create schema auth;
      create table auth.users(id uuid primary key);
      create function auth.jwt() returns jsonb language sql as $$ select '{"aal":"aal2"}'::jsonb $$;
      create function auth.uid() returns uuid language sql as $$ select current_setting('test.agent')::uuid $$;
    `);
    await db.exec(lire("schema").split("-- 5. Création")[0]);
    await db.exec(lire("ppe").split("-- 2. Référentiel")[0]);
    await db.exec(lire("conflits"));
    await db.exec(`
      insert into auth.users values(gen_random_uuid()),(gen_random_uuid());
      insert into vigie_profils(id,identifiant,nom,role,agence) select id,id::text,id::text,'front','Test' from auth.users;
      insert into vigie_dossiers(reference,agence,nom,prenoms) values('T1','Test','Fictif','Test');
      select set_config('test.agent',(select id::text from auth.users order by id limit 1),false);
    `);
    const lireDossier=async()=> (await db.query("select id,telephone,modifie_le::text as version,statut from vigie_dossiers")).rows[0];
    const {id}=await lireDossier();
    const envoyer=(tel,version=null,transmettre=false,autres={})=>db.query(
      "select vigie_saisir_dossier($1,$2,$3,null,$4)",[id, JSON.stringify({telephone:tel,...autres}),version,transmettre]);
    await envoyer("A");
    await db.exec("select set_config('test.agent',(select id::text from auth.users order by id desc limit 1),false)");
    await assert.rejects(envoyer("B"),/Conflit de version/);
    const actuel=await lireDossier();
    assert.equal(actuel.telephone,"A");
    await assert.rejects(envoyer("B",actuel.version,true),/Dossier incomplet/);
    assert.deepEqual(await lireDossier(),actuel);
    await envoyer("B",actuel.version,true,{justificatif_domicile_vu:true,type_piece:"CIP",numero_piece:"CIP-FICTIF",piece_identite_vue:true,adresse:"Test",profession:"Test",revenu_mensuel_declare:180000,sans_mandataire:true,ppe_reponse:"non"});
    assert.equal((await lireDossier()).statut,"transmis");
    await assert.rejects(envoyer("A",actuel.version),/Conflit de version/);
    console.log("OK — deux agents, version périmée, annulation transactionnelle, transmission et verrouillage.");
  } finally { await db.close(); }
}
verifier().catch(e=>{console.error(e.message,e.where);process.exitCode=1;});
