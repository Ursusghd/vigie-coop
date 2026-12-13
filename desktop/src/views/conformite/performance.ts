import { invoke } from "@tauri-apps/api/core";
import { bandeau, e, entete, nouvelleRacine, surface, texteErreur, vide } from "../central/commun";

const methodes = { comportement: "Profilage comportemental", fixe: "Dépôt ≥ 500 000 FCFA", complet: "Profilage + règles et réseau" };
type Methode = keyof typeof methodes;
type Cas = { cas: string; attendu: boolean } & Record<Methode, boolean>;
const ordre = Object.keys(methodes) as Methode[];
const verdict = (c: Cas, m: Methode) => c[m] ? (c.attendu ? "VP" : "FP") : (c.attendu ? "FN" : "VN");
const taux = (n: number, d: number) => d ? (100*n/d).toLocaleString("fr-FR",{maximumFractionDigits:1})+" %" : "Non calculable";

export function bilan(cas: Cas[], m: Methode) {
  const compter = (valeur: string) => cas.filter(c => verdict(c,m) === valeur).length;
  const [vp,fp,vn,fn] = ["VP","FP","VN","FN"].map(compter);
  return [methodes[m], vp, fp, vn, fn, taux(vp,vp+fp), taux(vp,vp+fn), taux(2*vp,2*vp+fp+fn)];
}

type Ligne = (string|number)[];
function tableau([titres,...corps]: Ligne[]) {
  return `<table class="table"><thead><tr>${titres.map(t=>`<th>${e(t)}</th>`).join("")}</tr></thead><tbody>${corps.map(l =>
    `<tr>${l.map(v=>`<td>${e(v)}</td>`).join("")}</tr>`).join("")}</tbody></table>`;
}

export async function renderPerformance(container: HTMLElement) {
  const racine = nouvelleRacine(container);
  racine.innerHTML = vide("Calcul des profils et des alertes sur le jeu fictif…");
  try {
    const observations = await invoke<Cas[]>("performance_moteur");
    if (!racine.isConnected) return;
    const mesures = [["Méthode","VP","FP","VN","FN","Précision","Rappel","F1"], ...ordre.map(m=>bilan(observations,m))];
    const detail = [["Compte et date","Attendu",...Object.values(methodes)], ...observations.map(c =>
      [c.cas,c.attendu ? "Signaler" : "Ordinaire", ...ordre.map(m=>verdict(c,m))])];
    racine.innerHTML = entete("Évaluation · novembre 2026", "Performance du moteur",
      `${observations.length} observations fictives · ${observations.filter(c=>c.attendu).length} cas à signaler · calcul local indépendant des comptes de production.`,
      '<button class="btn btn--primary" id="export-mesure">Exporter en CSV</button>') +
      '<p id="sortie" role="status"></p>' +
      surface("Comparaison sur les mêmes opérations",tableau(mesures),true) +
      surface("Comment lire les résultats", `<p>VP et VN sont les vrais positifs et négatifs. FP désigne une fausse alerte et FN un cas manqué. La précision mesure la part des alertes justifiées, le rappel la part des cas repérés. F1 combine ces deux mesures.</p>
      <p>Source : central/donnees-enrichies.sql, volet des 15 particuliers. Une observation par compte et journée active en novembre. Les mouvements du réseau P010 à P015 des 25 et 26 novembre forment un seul cas. Les cinq autres cas sont les scénarios P003 à P007. Les cotisations de tontine et les autres journées sont considérées ordinaires pour cette mesure des flux.</p>
      <p>La règle fixe ne vise que les dépôts individuels. Le profilage examine aussi les cumuls et les horaires. La troisième ligne ajoute les règles réglementaires et les réseaux. Ce jeu de démonstration ne mesure pas la performance en production.</p>`) +
      surface("Détail des observations",tableau(detail),true);
    const bouton = racine.querySelector<HTMLButtonElement>("#export-mesure")!;
    const sortie = racine.querySelector<HTMLElement>("#sortie")!;
    bouton.onclick = async () => {
      bouton.disabled = true;
      sortie.textContent = "Création du CSV…";
      try {
        const lignes = [...mesures,[],...detail].map(l=>l.map(String));
        sortie.textContent = "Fichier enregistré dans " + await invoke<string>("exporter_mesure",{lignes});
      } catch (x) { sortie.textContent = texteErreur(x); }
      finally { bouton.disabled = false; }
    };
  } catch(x) { racine.innerHTML = bandeau("",texteErreur(x)); }
}
