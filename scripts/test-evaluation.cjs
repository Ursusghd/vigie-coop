// Comparaison de la source SQL en UTC avec les données embarquées.
const {PGlite} = require("@electric-sql/pglite");
const fs = require("node:fs");
const assert = require("node:assert/strict");

async function verifier() {
  const db = new PGlite();
  const sql = fs.readFileSync(__dirname+"/../central/donnees-enrichies.sql","utf8");
  const lot = require("../desktop/src-tauri/assets/evaluation.json");
  try {
    await db.exec("begin; set time zone 'UTC';" +
      sql.slice(sql.indexOf("create or replace function pg_temp.h"),sql.indexOf("-- --- Entreprises")) +
      sql.slice(sql.indexOf("create temp table t_membres"),sql.indexOf("insert into public.companies")) +
      sql.slice(sql.indexOf("-- Activité ordinaire"),sql.indexOf("insert into public.transactions")));
    const data = (await db.query(`select reference,compte,jour::text||'T'||heure::text horodatage,
      sens,montant::int,canal,ville,type_op as type,contrepartie,pays from t_ops`)).rows;
    const clients = (await db.query(`select 'CPT-P'||lpad(n::text,3,'0') compte,
      nom,prenoms,ville,profession,revenu::int,ouvert::text ouverture,false morale from t_membres order by n`)).rows;
    assert.deepEqual(lot.clients,clients);
    const parRef = new Map(lot.operations.map(o=>[o.reference,o]));
    assert.equal(data.length,parRef.size);
    for(const o of data) assert.deepEqual({contrepartie:null,pays:null,...parRef.get(o.reference)},o);
    console.log("OK — PostgreSQL UTC et moteur embarqué concordent pour",clients.length,"clients et",data.length,"opérations.");
  } finally { await db.close(); }
}
verifier().catch(e=>{console.error(e.message);process.exitCode=1;});
