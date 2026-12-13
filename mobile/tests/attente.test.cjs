// Tests du module TypeScript réel avec serveur, session et stockage en mémoire.
const {test} = require("node:test");
const assert = require("node:assert/strict");
const ts = require("typescript");
const fs = require("node:fs");
const source = fs.readFileSync(require.resolve("../src/attente.ts"), "utf8");
const js = ts.transpileModule(source, {compilerOptions: {target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS}}).outputText;
class ErreurCentrale extends Error {
  constructor(nature) { super(nature); this.nature = nature; }
}
const saisie = {fonction:"vigie_enregistrer_dossier",parametres:{p_dossier:"D1"},libelle:"D1"};
const envoi = {...saisie,fonction:"vigie_transmettre_dossier"};
function contexte() {
  const etat = {id:"A", donnees:"[]", appels:[], plein:false};
  const api = {};
  const modules = {
    "./auth": {sessionActive: () => ({mode:"central",identifiant:etat.id})},
    "./central": {ErreurCentrale, appelerFonction: async (f,p) => {
      etat.appels.push(f);
      await etat.reponse?.(f,p);
    }}
  };
  const stockage = {
    getItem: () => etat.donnees,
    setItem: (_,v) => { if (etat.plein) throw Error("quota"); etat.donnees=v; }
  };
  new Function("exports","require","localStorage",js)(api, m => modules[m], stockage);
  return {etat, ...api};
}
test("une seule écriture hors ligne, aucune fausse confirmation si quota dépassé", () => {
  const c=contexte();
  c.etat.plein=true;
  assert.equal(c.mettreEnAttente(saisie,envoi),false);
  assert.equal(c.nombreEnAttente(),0);
});
test("refus de saisie : transmission dépendante supprimée, autre dossier préservé",async () => {
  const c=contexte();
  c.mettreEnAttente(saisie,envoi);
  c.mettreEnAttente({...saisie,parametres:{p_dossier:"D2"}});
  c.etat.reponse=(_,p)=>{if(p.p_dossier==="D1") throw new ErreurCentrale("refus");};
  const bilan=await c.envoyerAttente();
  assert.deepEqual(c.etat.appels,[saisie.fonction,saisie.fonction]);
  assert.equal(bilan.refus.length,2);
  assert.equal(bilan.envoyes,1);
  assert.equal(c.nombreEnAttente(),0);
});
test("réseau coupé après sauvegarde : seule la transmission est reprise",async () => {
  const c=contexte();
  c.mettreEnAttente(saisie,envoi);
  c.etat.reponse=f=>{if(f===envoi.fonction) throw new ErreurCentrale("reseau");};
  await c.envoyerAttente();
  assert.equal(c.nombreEnAttente(),1);
  assert.equal(c.dossierEnAttente("D1"),true);
  c.etat.reponse=null;
  await c.envoyerAttente();
  assert.deepEqual(c.etat.appels,[saisie.fonction,envoi.fonction,envoi.fonction]);
  assert.equal(c.dossierEnAttente("D1"),false);
});
test("changement de compte pendant un envoi : aucun transfert au nouveau compte",async () => {
  const c=contexte();
  c.mettreEnAttente(saisie,envoi);
  c.etat.reponse=()=>{c.etat.id="B";};
  await c.envoyerAttente();
  assert.equal(c.mettreEnAttente(saisie,envoi,"A"),false);
  assert.equal(c.nombreEnAttente(),0);
  assert.deepEqual(c.etat.appels,[saisie.fonction]);
  c.etat.id="A";
  assert.equal(c.nombreEnAttente(),1);
});
test("file illisible conservée",()=>{
  const c=contexte();
  c.etat.donnees="{";
  assert.equal(c.mettreEnAttente(saisie,envoi),false);
  assert.equal(c.etat.donnees,"{");
});
test("deux déclenchements simultanés ne doublent pas les actes",async()=>{
  const c=contexte();
  c.mettreEnAttente(saisie,envoi);
  await Promise.all([c.envoyerAttente(),c.envoyerAttente()]);
  assert.deepEqual(c.etat.appels,[saisie.fonction,envoi.fonction]);
});
test("conflit : conserver la copie isolée, poursuivre les autres dossiers, retrait par auteur",async()=>{
  const c=contexte();
  c.mettreEnAttente({...saisie,fonction:"vigie_saisir_dossier",parametres:{p_dossier:"D1",p_champs:{profession:"Test"},p_transmettre:true}});
  c.mettreEnAttente({...saisie,parametres:{p_dossier:"D2"}});
  c.etat.reponse=(_,p)=>{if(p.p_dossier==="D1") throw new ErreurCentrale("refus");};
  const b=await c.envoyerAttente();
  assert.equal(b.envoyes,1);
  assert.equal(b.refus.length,1);
  assert.equal(c.conflitDossier("D1").parametres.p_champs.profession,"Test");
  await c.envoyerAttente();
  assert.equal(c.etat.appels.length,2);
  c.etat.id="B";
  assert.equal(c.conflitDossier("D1"),undefined);
  c.retirerConflit("D1");
  c.etat.id="A";
  assert.equal(c.nombreEnAttente(),1);
  assert.equal(c.retirerConflit("D1"),true);
  assert.equal(c.nombreEnAttente(),0);
});
