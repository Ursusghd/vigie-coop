import { soldesParDevise } from "../../../../shared/soldes";
import { lireClient, lireClients, type ClientResume, type FicheClient } from "../../central-api";
import { severityBadge } from "../../components/severity";
import { navigate } from "../../router";
import { selectionnerAlerte } from "../../selection";
import { bandeau, champ, e, entete, jour, montant, nouvelleRacine, selection, surface, texteErreur, vide } from "./commun";

const RISQUE: Record<string, string> = { low: "Faible", medium: "Moyen", high: "Élevé" };
const KYC: Record<string, string> = { pending: "En attente", in_review: "En revue", approved: "Approuvé", rejected: "Rejeté", expired: "Expiré" };
const PIECE: Record<string, string> = { valid: "Valide", expired: "Expirée", missing: "Manquante", rejected: "Rejetée" };
const COMPTE: Record<string, string> = { active: "Actif", dormant: "Dormant", blocked: "Bloqué", closed: "Clos" };

const tableau = (colonnes: string[], lignes: string[][], absence: string) =>
  lignes.length
    ? `<table class="table"><thead><tr>${colonnes.map((c) => `<th>${e(c)}</th>`).join("")}</tr></thead><tbody>${lignes
        .map((l) => `<tr>${l.map((v) => `<td>${v}</td>`).join("")}</tr>`).join("")}</tbody></table>`
    : `<p style="padding:var(--space-4);">${e(absence)}</p>`;

export function libelleOperation(o: FicheClient["operations"][number]): string {
  const type = { depot: "Dépôt espèces", retrait: "Retrait espèces", virement: o.sens === "credit" ? "Virement reçu" : "Virement émis" };
  return o.type ? type[o.type] : (o.libelle ?? "Opération");
}

/** Blocs de la fiche client, repris sous le détail d'une alerte. */
export function blocsClient(c: FicheClient): string {
  return `
    ${surface("Client", `<div class="field-grid">
      ${champ("Nom", c.nom)}${champ("Numéro client", c.numero)}
      ${champ("Type", c.particulier ? "Particulier" : (c.formeJuridique ?? "Entreprise"))}${champ("Activité", c.activite)}
      ${c.particulier
        ? champ("NPI", c.npi) + champ("Date de naissance", jour(c.dateNaissance)) + champ("Revenu mensuel déclaré", c.revenuMensuel === null ? "" : montant(c.revenuMensuel))
        : champ("RCCM", c.rccm) + champ("Chiffre d'affaires annuel", c.chiffreAffaires === null ? "" : montant(c.chiffreAffaires))}
      ${champ("Ville", c.ville)}${champ("Entrée en relation", jour(c.entree))}
      ${champ("Niveau de risque", RISQUE[c.risque ?? ""] ?? c.risque)}${champ("Dossier KYC", KYC[c.kyc ?? ""] ?? c.kyc)}
      ${champ("Personne politiquement exposée", c.ppe ? "Oui, vigilance renforcée (art. 29)" : "Non")}
    </div>`)}
    ${surface("Solde comptable consolidé · hors comptes clos", e(soldesParDevise(c.comptes).join(" · ") || "Aucun compte non clos"))}
    ${surface("Comptes", tableau(["Numéro", "Libellé", "Solde", "Ouvert le", "Statut"],
      c.comptes.map((x) => [e(x.numero), e(x.libelle), montant(x.solde, x.devise), jour(x.ouvert), COMPTE[x.statut] ?? e(x.statut)]), "Aucun compte."), true)}
    ${surface("30 dernières opérations", tableau(["Date", "Opération", "Compte", "Montant", "Contrepartie"],
      c.operations.map((o) => [`${jour(o.date)}${o.heure ? ` ${e(o.heure)}` : ""}`, e(libelleOperation(o)), e(o.compte),
        `${o.sens === "debit" ? "−" : "+"} ${montant(o.montant, o.devise)}`, e([o.contrepartie, o.pays].filter(Boolean).join(" · ") || "—")]), "Aucune opération."), true)}
    ${c.particulier ? "" : surface("Bénéficiaires effectifs", tableau(["Nom", "Nationalité", "Part", "PPE"],
      c.beneficiaires.map((b) => [e(b.nom), e(b.nationalite), b.part === null ? "—" : `${Number(b.part).toLocaleString("fr-FR")} %`, b.ppe ? "Oui" : "Non"]), "Aucun bénéficiaire déclaré."), true)}
    ${c.mandataires.length ? surface("Mandataires", tableau(["Nom", "Fonction", "Compte"], c.mandataires.map((m) => [e(m.nom), e(m.fonction), e(m.compte)]), ""), true) : ""}
    ${surface("Pièces du dossier", tableau(["Pièce", "Statut", "Expire le"],
      c.pieces.map((p) => [e(p.type), PIECE[p.statut] ?? e(p.statut), jour(p.expire)]), "Aucune pièce."), true)}`;
}

export function renderClientsCentraux(container: HTMLElement) {
  const racine = nouvelleRacine(container);
  let clients: ClientResume[] = [];
  racine.innerHTML = `${entete("Base centrale", "Clients", "Entreprises et membres particuliers.")}
    <div class="queue-toolbar"><label class="search-field"><span>Recherche</span><input id="recherche" placeholder="Nom, numéro, ville ou activité" /></label></div>
    <section class="surface"><div class="surface__body surface__body--flush table-scroll" id="liste">${vide("Chargement…")}</div></section>`;
  const liste = racine.querySelector<HTMLElement>("#liste")!;
  const saisie = racine.querySelector<HTMLInputElement>("#recherche")!;

  const dessiner = () => {
    const q = saisie.value.trim().toLowerCase();
    const vus = clients.filter((c) => [c.nom, c.numero, c.ville, c.activite].join(" ").toLowerCase().includes(q));
    liste.innerHTML = vus.length
      ? `<table class="table"><thead><tr><th>Client</th><th>Type</th><th>Ville</th><th>Risque</th><th>PPE</th><th>Alertes</th><th></th></tr></thead><tbody>${vus
          .map((c) => `<tr><td>${e(c.nom)}<small>${e(c.numero)} · ${e(c.activite)}</small></td><td>${c.particulier ? "Particulier" : "Entreprise"}</td><td>${e(c.ville)}</td>
            <td>${RISQUE[c.risque ?? ""] ?? "—"}</td><td>${c.ppe ? "Oui" : "Non"}</td><td>${c.alertes}</td><td><button class="btn btn--sm" data-client="${c.id}">Ouvrir</button></td></tr>`).join("")}</tbody></table>`
      : vide("Aucun client ne correspond");
    liste.querySelectorAll<HTMLElement>("[data-client]").forEach((b) =>
      b.addEventListener("click", () => {
        selection.client = Number(b.dataset.client);
        navigate("/client");
      }),
    );
  };
  saisie.addEventListener("input", dessiner);
  lireClients()
    .then((c) => {
      clients = c;
      dessiner();
    })
    .catch((x) => (liste.innerHTML = bandeau("", texteErreur(x))));
}

export function renderClientCentral(container: HTMLElement) {
  const racine = nouvelleRacine(container);
  if (selection.client === null) {
    navigate("/clients");
    return;
  }
  racine.innerHTML = vide("Chargement…");
  lireClient(selection.client)
    .then((c) => {
      racine.innerHTML = `${entete(c.numero, c.nom, "Cette consultation est inscrite au journal.", `<button class="btn" id="retour">← Clients</button>`)}
        ${c.alertes.length ? surface("Alertes", `<div style="display:grid;gap:var(--space-2);">${c.alertes
          .map((a) => `<div>${severityBadge(a.gravite)} <button class="lien" data-alerte="${e(a.reference)}">${e(a.reference)} · ${e(a.categorie)}</button></div>`).join("")}</div>`) : ""}
        ${blocsClient(c)}`;
      racine.querySelectorAll<HTMLElement>("[data-alerte]").forEach((b) =>
        b.addEventListener("click", () => {
          selectionnerAlerte(b.dataset.alerte!);
          navigate("/alerte");
        }),
      );
      racine.querySelector("#retour")!.addEventListener("click", () => navigate("/clients"));
    })
    .catch((x) => (racine.innerHTML = bandeau("", texteErreur(x))));
}
