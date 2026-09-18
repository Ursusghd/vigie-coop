// Connexion optionnelle à l'API locale exposée par le poste de conformité
// (voir desktop/src-tauri/src/api.rs). Le mobile fonctionne entièrement sans
// elle : au démarrage, une seule tentative, avec un délai court, et un repli
// silencieux sur les données de démonstration si le poste n'est pas
// joignable (hors ligne, sur un autre réseau, éteint). Aucune donnée ne
// transite ailleurs qu'entre l'agence et son propre poste.

import { alertes, type Alerte } from "./data";

const DELAI_TENTATIVE_MS = 1500;

/** Adresse du poste de conformité sur le réseau de l'agence. Modifiable
 * depuis l'écran de connexion ou conservée d'une session à l'autre. */
const CLE_ADRESSE = "vigiecoop.mobile.adresse_poste";

export function adressePosteEnregistree(): string {
  try {
    return localStorage.getItem(CLE_ADRESSE) ?? "";
  } catch {
    return "";
  }
}

export function enregistrerAdressePoste(adresse: string) {
  try {
    localStorage.setItem(CLE_ADRESSE, adresse.trim());
  } catch {
    /* stockage indisponible : la saisie reste valable pour la session en cours */
  }
}

interface AlerteProfilApi {
  id: string;
  clientNomComplet: string;
  typeAlerte: string;
  etage: "comportemental" | "reglementaire";
  motif: string;
  referenceLegale: string | null;
  detecteLe: string;
  statut: string;
}

interface AlerteRegleApi {
  id: string;
  clientNomComplet: string;
  regleLibelle: string;
  montantConstate: number;
  severite: "informative" | "a_verifier" | "grave";
  motif: string;
  detecteLe: string;
}

function graviteDepuisEtage(etage: AlerteProfilApi["etage"]): Alerte["gravite"] {
  return etage === "reglementaire" ? "critique" : "moderee";
}

function graviteDepuisSeverite(severite: AlerteRegleApi["severite"]): Alerte["gravite"] {
  if (severite === "grave") return "critique";
  if (severite === "a_verifier") return "elevee";
  return "moderee";
}

function minutesDepuis(horodatage: string): number {
  const date = new Date(horodatage.includes("T") ? horodatage : horodatage.replace(" ", "T"));
  if (Number.isNaN(date.getTime())) return 0;
  return Math.max(0, Math.round((Date.now() - date.getTime()) / 60000));
}

/** Va chercher les alertes du poste de conformité et les ajoute à la file
 * locale (sans dupliquer celles déjà connues). N'échoue jamais bruyamment :
 * une erreur réseau laisse simplement la file telle qu'elle était. */
export async function synchroniserAvecLePoste(adresseBase?: string): Promise<{ ajoutees: number } | null> {
  const base = (adresseBase ?? adressePosteEnregistree()).trim();
  if (!base) return null;

  const controleur = new AbortController();
  const delai = setTimeout(() => controleur.abort(), DELAI_TENTATIVE_MS);
  try {
    const reponse = await fetch(`${base.replace(/\/$/, "")}/api/alertes`, { signal: controleur.signal });
    if (!reponse.ok) return null;
    const donnees = (await reponse.json()) as { profilage: AlerteProfilApi[]; regles: AlerteRegleApi[] };

    const connues = new Set(alertes.map((a) => a.id));
    let ajoutees = 0;

    for (const a of donnees.profilage) {
      if (connues.has(a.id)) continue;
      alertes.push({
        id: a.id,
        gravite: graviteDepuisEtage(a.etage),
        categorie: "profil",
        echeanceMinutes: null,
        recueIlYaMinutes: minutesDepuis(a.detecteLe),
        client: a.clientNomComplet,
        comptes: "",
        motifs: [a.motif],
        montant: 0,
        fondement: a.referenceLegale ?? "Profilage comportemental",
        luePar: null,
        priseEnChargePar: null,
        actionsPrises: [],
      });
      ajoutees += 1;
    }

    for (const a of donnees.regles) {
      if (connues.has(a.id)) continue;
      alertes.push({
        id: a.id,
        gravite: graviteDepuisSeverite(a.severite),
        categorie: "profil",
        echeanceMinutes: null,
        recueIlYaMinutes: minutesDepuis(a.detecteLe),
        client: a.clientNomComplet,
        comptes: "",
        motifs: [a.motif],
        montant: a.montantConstate,
        fondement: `Règle Coopec : ${a.regleLibelle}`,
        luePar: null,
        priseEnChargePar: null,
        actionsPrises: [],
      });
      ajoutees += 1;
    }

    return { ajoutees };
  } catch {
    // Hors ligne, poste éteint, adresse fausse : le mode dégradé reprend la
    // main sans que l'agent ait à s'en préoccuper.
    return null;
  } finally {
    clearTimeout(delai);
  }
}
