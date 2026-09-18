import { invoke } from "@tauri-apps/api/core";
import type { Session } from "./auth";

// Règles locales définies par la Coopec elle-même (voir src-tauri/src/regles.rs).
// Rappel du garde-fou côté métier : une règle locale ne bloque jamais rien,
// elle produit une alerte que l'agent de conformité instruit.

export type ChampRegle = "montant_operation" | "cumul_periode";
export type ComparateurRegle =
  | "superieur"
  | "superieur_egal"
  | "inferieur"
  | "inferieur_egal"
  | "entre";
export type PeriodeRegle =
  | "instantanee"
  | "heures_glissantes"
  | "jour_calendaire"
  | "semaine_calendaire"
  | "mois_calendaire";
export type SeveriteRegle = "informative" | "a_verifier" | "grave";

export interface RegleLocaleInput {
  libelle: string;
  champ: ChampRegle;
  comparateur: ComparateurRegle;
  valeur: number;
  valeurMax: number | null;
  periode: PeriodeRegle;
  periodeHeures: number | null;
  severite: SeveriteRegle;
  motif: string;
}

export interface RegleLocale extends RegleLocaleInput {
  id: string;
  phrase: string;
  statut: "active" | "suspendue";
  creePar: string;
  creeLe: string;
  modifiePar: string | null;
  modifieLe: string | null;
  version: number;
}

export interface HistoriqueRegle {
  version: number;
  snapshot: RegleLocaleInput;
  acteur: string;
  horodatage: string;
}

export interface AlerteRegle {
  id: string;
  regleId: string;
  regleLibelle: string;
  severite: SeveriteRegle;
  clientReference: string;
  clientNomComplet: string;
  montantConstate: number;
  periodeDebut: string | null;
  periodeFin: string | null;
  motif: string;
  detecteLe: string;
  statut: "ouverte" | "traitee";
}

export function creerRegle(session: Session, entree: RegleLocaleInput): Promise<RegleLocale> {
  return invoke<RegleLocale>("creer_regle_locale", { entree, acteur: session.nom });
}

export function modifierRegle(
  session: Session,
  id: string,
  entree: RegleLocaleInput
): Promise<RegleLocale> {
  return invoke<RegleLocale>("modifier_regle_locale", { id, entree, acteur: session.nom });
}

export function changerStatutRegle(
  session: Session,
  id: string,
  statut: "active" | "suspendue"
): Promise<void> {
  return invoke<void>("changer_statut_regle_locale", { id, statut, acteur: session.nom });
}

export function listerRegles(): Promise<RegleLocale[]> {
  return invoke<RegleLocale[]>("list_regles_locales");
}

export function historiqueRegle(regleId: string): Promise<HistoriqueRegle[]> {
  return invoke<HistoriqueRegle[]>("historique_regle_locale", { regleId });
}

/** Passe les transactions connues au moteur de règles. Renvoie le nombre de nouvelles alertes. */
export function evaluerRegles(): Promise<number> {
  return invoke<number>("evaluer_regles_locales");
}

export function listerAlertesRegles(): Promise<AlerteRegle[]> {
  return invoke<AlerteRegle[]>("list_regles_locales_alertes");
}

// --- Aperçu en langage naturel ----------------------------------------------
// Reproduit exactement le gabarit de `generer_phrase` (regles.rs) pour que
// l'agent voie, pendant la saisie, la phrase qui sera réellement enregistrée.
// La phrase qui fait foi reste celle renvoyée par le backend et stockée avec
// la règle : cet aperçu ne sert qu'à la saisie.

export function formaterFCFA(montant: number): string {
  const entier = Math.round(Math.abs(montant)).toString();
  const avecSeparateurs = entier.replace(/\B(?=(\d{3})+(?!\d))/g, " ");
  return `${montant < 0 ? "-" : ""}${avecSeparateurs} FCFA`;
}

export function apercuPhrase(regle: RegleLocaleInput): string {
  const sujet =
    regle.champ === "montant_operation"
      ? "le montant d'une opération"
      : "le cumul des opérations d'un même client";

  const comparaison = {
    superieur: `est supérieur à ${formaterFCFA(regle.valeur)}`,
    superieur_egal: `est supérieur ou égal à ${formaterFCFA(regle.valeur)}`,
    inferieur: `est inférieur à ${formaterFCFA(regle.valeur)}`,
    inferieur_egal: `est inférieur ou égal à ${formaterFCFA(regle.valeur)}`,
    entre: `est compris entre ${formaterFCFA(regle.valeur)} et ${formaterFCFA(
      regle.valeurMax ?? regle.valeur
    )}`,
  }[regle.comparateur];

  const periode = {
    instantanee: "sur cette seule opération",
    heures_glissantes: `sur une fenêtre glissante de ${regle.periodeHeures ?? 24} heures`,
    jour_calendaire: "sur la journée calendaire",
    semaine_calendaire: "sur la semaine calendaire",
    mois_calendaire: "sur le mois calendaire",
  }[regle.periode];

  const severite = {
    informative: "une alerte informative",
    a_verifier: "une alerte à vérifier par l'agent de conformité",
    grave: "une alerte grave, à traiter en priorité par l'agent de conformité",
  }[regle.severite];

  return `Si ${sujet} ${comparaison}, ${periode}, alors : générer ${severite}. Le système n'exécute jamais de blocage automatique.`;
}
