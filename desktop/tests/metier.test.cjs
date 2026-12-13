// Le moteur Tauri et le DOM sont remplacés par des doubles en mémoire.
const {test} = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const ts = require("typescript");
function charger(fichier, modules) {
  const source = fs.readFileSync(require.resolve("../src/views/" + fichier + ".ts"),"utf8");
  const js = ts.transpileModule(source,{compilerOptions:{target:ts.ScriptTarget.ES2021,module:ts.ModuleKind.CommonJS}}).outputText;
  const api={};
  new Function("exports","require",js)(api, m => modules[m]);
  return api;
}
function contexte() {
  const zone = {};
  const bouton = {addEventListener:(_,fn)=>{bouton.clic=fn;}};
  const racine = {isConnected:true,addEventListener(){},querySelector:s=>s==="#synthese"?zone:bouton};
  const commun = charger("central/commun",{});
  const definitions = {
    "../central/commun":{...commun,nouvelleRacine:()=>racine},
    "../../auth":{sessionActive:()=>null},
    "../../identity-api":{
      listerCorrespondances:async()=>[
        {typeListe:"sanction",decision:null,clientNomComplet:"<Fictif>",detecteLe:"2026",motif:"Test"},
        {typeListe:"sanction",decision:"ecartee",clientNomComplet:"Écarté",decidePar:"Agent"},
      ],
      listerPpe:async()=>[],listerRapprochements:async()=>[],etatSources:async()=>[],
    },
    "../../profilage-api":{listerProfils:async()=>[],listerAlertesProfil:async()=>[]},
    "../../regles-api":{listerAlertesRegles:async()=>[]},
  };
  return {definitions,zone,racine,bouton};
}
test("tableau local : décisions exclues, nom échappé, pas de fausse fraîcheur",async()=>{
  const c=contexte();
  charger("conformite/tableau-bord",c.definitions).renderTableauBordConformite({});
  await new Promise(setImmediate);
  assert.match(c.zone.innerHTML,/&lt;Fictif&gt;/);
  assert.doesNotMatch(c.zone.innerHTML,/Écarté|<Fictif>/);
  assert.match(c.zone.innerHTML,/Aucune source enregistrée/);
});
test("panne partielle : profil indisponible, sanctions toujours lisibles",async()=>{
  const c=contexte();
  c.definitions["../../profilage-api"].listerAlertesProfil=async()=>{throw Error("indisponible");};
  charger("conformite/tableau-bord",c.definitions).renderTableauBordConformite({});
  await new Promise(setImmediate);
  assert.match(c.zone.innerHTML,/Résultats partiels/);
  assert.match(c.zone.innerHTML,/Lecture indisponible/);
  assert.match(c.zone.innerHTML,/&lt;Fictif&gt;/);
});
test("rapport : registre nominatif à l’écran, export agrégé sans noms",async()=>{
  const c=contexte();
  await charger("conformite/rapports",c.definitions).renderRapports({});
  assert.match(c.racine.innerHTML,/Écarté/);
  let contenu;
  const lien={click(){contenu=fetch(this.href).then(r=>r.text());}};
  global.document={createElement:()=>lien};
  const minuterie=global.setTimeout;
  try {
    global.setTimeout=()=>{};
    c.bouton.clic();
    const csv=await contenu;
    assert.match(csv,/Sanctions à examiner;1/);
    assert.doesNotMatch(csv,/Fictif|Agent|Écarté/);
  } finally {
    global.setTimeout=minuterie;
    delete global.document;
    URL.revokeObjectURL(lien.href);
  }
});
test("performance : matrice, taux et dénominateurs nuls",()=>{
  const {bilan}=charger("conformite/performance",{});
  const lignes=[ [true,true], [false,true], [true,false], [false,false] ].map(([attendu,fixe])=>({attendu,fixe}));
  assert.deepEqual(bilan(lignes,"fixe").slice(1),[1,1,1,1,"50 %","50 %","50 %"]);
  assert.equal(bilan([],"fixe")[7],"Non calculable");
});
test("ONU : publication vieille de 7 jours puis 8 jours, même après synchronisation",()=>{
  const {statutOnu}=charger("etat",{});
  const liste=[{versionListe:"ONU-2026-10-01",synchroniseLe:"2026-10-09"}];
  assert.equal(statutOnu(liste,Date.parse("2026-10-08")).alerte,false);
  assert.equal(statutOnu(liste,Date.parse("2026-10-09")).alerte,true);
  assert.equal(statutOnu([]).alerte,true);
});
test("aide : seule la référence est transmise, refus si la trace échoue",async()=>{
  const zone={};
  const appels=[];
  const {afficherAide}=charger("conformite/assistant",{
    "@tauri-apps/api/core":{invoke:async (...args)=>{appels.push(args); if(appels.length===2) throw Error("journal indisponible");}},
    "../central/commun":charger("central/commun",{}),
  });
  await afficherAide(zone,"AL-1","PPE 0123456789");
  assert.deepEqual(appels,[["consulter_aide",{reference:"AL-1"}]]);
  assert.doesNotMatch(zone.innerHTML,/0123456789/);
  const autre={};
  await afficherAide(autre,"AL-2");
  assert.equal(autre.textContent,"journal indisponible");
  assert.equal(autre.innerHTML,undefined);
});
