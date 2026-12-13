import { centiemesParDevise } from "../../../../shared/soldes";
import type { AlerteCentrale, FicheClient } from "../../central-api";
import { clients, type Client } from "../../data/clients";
import { alertes, type Alerte } from "../../data/mock";
import { selectionnerAlerte } from "../../selection";
import { libelleOperation } from "./clients";
import { instant, jour } from "./commun";
import { familleDe } from "../../familles";

// La fiche d'analyse et la déclaration CENTIF se pré-remplissent depuis une
// alerte et un client au format des écrans existants. On y traduit l'alerte
// centrale, en mémoire seulement, plutôt que de dupliquer ces deux formulaires.

let restaurer: (() => void) | undefined;

export function oublierInstruction() {
  restaurer?.();
  restaurer = undefined;
}

export function preparerInstruction(a: AlerteCentrale, c: FicheClient) {
  // Opérations visées : celles des jours cités par les motifs.
  const joursCites = new Set(a.motifs.join(" ").match(/\d{2}\/\d{2}\/\d{4}/g) ?? []);
  const operations = c.operations.filter((o) => o.devise === "XOF");
  const famille = familleDe(a.categorie);
  const alerte: Alerte = {
    id: a.reference,
    gravite: a.gravite,
    client: a.client,
    categorie: famille === "compte_mule" ? "compte_mule" : famille === "reseau" || famille === "mandataires" ? "reseau" : "profil",
    statut: a.prise_en_charge_nom ? "en_analyse" : "nouvelle",
    assignee: a.prise_en_charge_nom,
    motifs: a.motifs,
    explication: a.motifs.join("\n"),
    fondement: a.fondement,
    transactionIds: operations.filter((o) => joursCites.has(jour(o.date))).map((o) => o.reference),
    declencheeLe: jour(a.recue_le),
    recueA: instant(a.recue_le),
    luePar: a.lue_par_nom,
  };
  const totaux = centiemesParDevise(c.comptes);
  if (typeof totaux === "string") throw new Error(totaux);
  const xof = Number(totaux.get("XOF") ?? 0n);
  if (!Number.isSafeInteger(xof)) throw new Error("Solde trop élevé pour la fiche d’analyse.");
  const client: Client = {
    id: `central-${c.id}`,
    nom: c.nomFamille ?? c.nom,
    prenoms: c.prenoms ?? "",
    dateNaissance: c.dateNaissance ? jour(c.dateNaissance) : "",
    lieuNaissance: "",
    nationalite: "",
    sexe: "",
    npi: c.npi ?? "",
    typePiece: c.npi ? "NPI" : "",
    numeroPiece: c.npi ?? "",
    telephone: c.telephone ?? "",
    adresse: c.adresse ?? c.ville ?? "",
    profession: c.activite ?? "",
    activite: c.activite ?? "",
    objetRelation: c.particulier ? "Compte de particulier" : "Compte d'entreprise",
    dateEntreeRelation: c.entree ? jour(c.entree) : "",
    agenceOuverture: c.ville ?? "",
    agentOuverture: "",
    comptes: c.comptes.map((x) => x.numero),
    soldeGlobal: xof / 100,
    mandataires: [],
    ppe: c.ppe,
    societe: c.particulier ? undefined : { formeJuridique: c.formeJuridique ?? "", rccm: c.rccm ?? "" },
    profil: {
      segment: c.particulier ? "Particulier" : "Entreprise", seuilActuel: 0, plafondLegal: 0, revenuDeclare: c.revenuMensuel ?? 0,
      volumeObserve: 0, seuilPrecedent: 0, derniereMiseAJour: "", confiance: "etabli", nombreOperations: operations.length,
    },
    transactions: operations.map((o) => ({
      id: o.reference,
      compteOperant: o.compte,
      mandataire: null,
      destinataire: o.contrepartie ?? "",
      dateHeure: `${jour(o.date)}${o.heure ? ` ${o.heure}` : ""}`,
      somme: Number(o.montant),
      type: ({ "Dépôt espèces": "Dépôt espèces", "Retrait espèces": "Retrait", "Virement reçu": "Virement entrant" } as const)[
        libelleOperation(o) as "Dépôt espèces" | "Retrait espèces" | "Virement reçu"
      ] ?? (o.sens === "credit" ? "Virement entrant" : "Virement sortant"),
      agent: "",
      agence: c.ville ?? "",
    })),
    reseau: { noeuds: [], liens: [] },
    alerteId: a.reference,
  };
  oublierInstruction();
  // Les écrans partagés consultent la première entrée correspondante.
  // Ne jamais écraser une fiche de démonstration ni conserver une fiche
  // centrale en mémoire après changement de session.
  alertes.unshift(alerte);
  clients.unshift(client);
  restaurer = () => {
    const i = alertes.indexOf(alerte);
    const j = clients.indexOf(client);
    if (i >= 0) alertes.splice(i, 1);
    if (j >= 0) clients.splice(j, 1);
  };
  selectionnerAlerte(alerte.id);
}
