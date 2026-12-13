import { invoke } from "@tauri-apps/api/core";
import { sessionActive } from "../auth";
import { lireListesPpe } from "../central-api";
import { etatSources } from "../identity-api";
import { champ, entete, instant, nouvelleRacine, surface, texteErreur } from "./central/commun";

export function statutOnu(sources: Awaited<ReturnType<typeof etatSources>>, maintenant = Date.now()) {
  const source = sources.find(s => s.versionListe?.startsWith("ONU-"));
  const date = source?.versionListe.slice(4);
  const age = date ? Math.floor(maintenant/86400000) - Date.parse(date)/86400000 : NaN;
  const etat = !Number.isFinite(age) || age < 0 ? "date à vérifier"
    : age > 7 ? "périmée" : source?.fraiche === false ? "synchronisation à vérifier" : "";
  return { texte: ["ONU", date, etat && "⚠ " + etat].filter(Boolean).join(" · "), alerte: !!etat };
}

type Poste = {version:string; base:number; sqlite:string; api:boolean; reseau:boolean; port:number; onu:string; url:string};
type Centrale = {configuree:boolean; enLigne:boolean|null; actesEnAttente:number};

export async function renderEtat(container: HTMLElement) {
  const zone = nouvelleRacine(container);
  zone.innerHTML = entete("Installation","À propos / état","État à l’ouverture de cet écran") +
    '<div id="poste">Lecture des versions…</div><div id="listes">Lecture des listes…</div><div id="ppe"></div>';
  async function section(id:string, lire:()=>Promise<string>) {
    const bloc = zone.querySelector<HTMLElement>("#"+id)!;
    try { bloc.innerHTML = await lire(); } catch (err) { bloc.textContent = texteErreur(err); }
  }
  void section("poste",async () => {
    const [p,c] = await Promise.all([invoke<Poste>("etat_poste"),invoke<Centrale>("etat_centrale")]);
    return surface("Vigie Coop", champ("Application",p.version)+champ("Base de profilage","Schéma "+p.base+" · SQLite "+p.sqlite)+
      champ("Base centrale", !c.configuree ? "Non configurée" : c.enLigne === null ? "En attente du contrôle" : c.enLigne ? "En ligne" : "Hors ligne")+
      champ("Actes en attente",c.actesEnAttente)+champ("API mobile", (p.api ? (p.reseau ? "En écoute sur le réseau local" : "En écoute sur ce poste uniquement") : "Arrêtée")+" · port "+p.port)+
      champ("Aide locale","Sans modèle ni transfert")+champ("Source ONU",p.url)+champ("Actualisation quotidienne",p.onu));
  });
  void section("listes",async () => {
    const sources = await etatSources();
    return surface("Listes locales",champ("Péremption au-delà de 7 jours",statutOnu(sources).texte)+
      (sources.map(s=>champ(s.source, s.versionListe+" · synchronisation "+instant(s.synchroniseLe.replace(" ","T").replace(/(T[0-9:]{8})$/, "$1Z"))+" · "+s.nbEntrees+" entrées")).join("") || "Aucune liste locale."));
  });
  const session = sessionActive();
  if (session?.centrale && session.role === "conformite") void section("ppe",async () => {
    zone.querySelector("#ppe")!.textContent = "Lecture des sources PPE centrales…";
    const pays = await lireListesPpe();
    return surface("Listes PPE centrales",pays.flatMap(p=>p.sources.map(s=>champ(p.nom+" · "+s.nom,
      s.etat+" · dernier succès "+instant(s.dernierSucces)+" · lecture "+instant(s.derniereLecture)))).join("") || "Aucune source configurée.");
  });
}
