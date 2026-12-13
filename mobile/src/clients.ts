import { soldesParDevise } from "../../shared/soldes";
// Fiche d'un client de la base centrale, affichée sous le détail d'une alerte,
// et pièces à renouveler côté front officer.

import type { Session } from "./auth";
import { chargerPieces, ErreurCentrale, renouvelerPiece, type FicheClient, type PieceClient } from "./central";
import { app, echapper, estEcranCourant, nouvelEcran } from "./ui";

const RISQUE: Record<string, string> = { low: "Faible", medium: "Moyen", high: "Élevé" };
const PIECE: Record<string, string> = { valid: "Valide", expired: "Expirée", missing: "Manquante", rejected: "Rejetée" };

const jour = (d: string | null) => (d ? d.slice(0, 10).split("-").reverse().join("/") : "—");
const somme = (m: number, devise: string) => `${Number(m).toLocaleString("fr-FR")} ${devise === "XOF" ? "FCFA" : echapper(devise)}`;
const ligne = (a: string, b: string) => `<div class="ligne"><span>${a}</span><span>${b}</span></div>`;
const bloc = (titre: string, lignes: string[]) =>
  lignes.length ? `<div class="bloc"><div class="bloc__titre">${titre}</div>${lignes.join("")}</div>` : "";

export function blocsClient(c: FicheClient): string {
  const type = (o: FicheClient["operations"][number]) =>
    o.type === "depot" ? "Dépôt" : o.type === "retrait" ? "Retrait" : o.type === "virement" ? "Virement" : echapper(o.libelle ?? "Opération");
  return [
    bloc("Client", [
      ligne("Numéro", echapper(c.numero)),
      ligne("Type", c.particulier ? "Particulier" : "Entreprise"),
      ligne("Activité", echapper(c.activite ?? "—")),
      c.particulier
        ? ligne("Revenu mensuel déclaré", c.revenuMensuel === null ? "—" : somme(c.revenuMensuel, "XOF"))
        : ligne("Chiffre d'affaires", c.chiffreAffaires === null ? "—" : somme(c.chiffreAffaires, "XOF")),
      ligne("Ville", echapper(c.ville ?? "—")),
      ligne("Client depuis", jour(c.entree)),
      ligne("Niveau de risque", RISQUE[c.risque ?? ""] ?? "—"),
      ligne("Personne politiquement exposée", c.ppe ? "Oui" : "Non"),
    ]),
    bloc("Solde comptable consolidé · hors comptes clos", [echapper(soldesParDevise(c.comptes).join(" · ") || "Aucun compte non clos")]),
    bloc("Comptes", c.comptes.map((x) => ligne(echapper(x.numero), somme(x.solde, x.devise)))),
    bloc("Dernières opérations", c.operations.slice(0, 10).map((o) =>
      ligne(`${jour(o.date)}${o.heure ? ` ${echapper(o.heure)}` : ""}<br>${type(o)}${o.pays ? ` · ${echapper(o.pays)}` : ""}`,
        `${o.sens === "debit" ? "−" : "+"} ${somme(o.montant, o.devise)}`))),
    bloc("Bénéficiaires effectifs", c.beneficiaires.map((b) =>
      ligne(`${echapper(b.nom)}${b.ppe ? " · PPE" : ""}`, b.part === null ? "—" : `${Number(b.part).toLocaleString("fr-FR")} %`))),
    bloc("Pièces du dossier", c.pieces.map((p) => ligne(echapper(p.type), `${PIECE[p.statut] ?? echapper(p.statut)}${p.expire ? ` · ${jour(p.expire)}` : ""}`))),
  ].join("");
}

/** Front officer : pièces expirées ou manquantes, tous clients confondus. */
export function ecranPieces(_session: Session, retour: () => void, surSessionPerdue: (message: string) => void) {
  const numero = nouvelEcran();
  let pieces: PieceClient[] | null = null;

  const message = (err: unknown) => {
    if (err instanceof ErreurCentrale && err.nature === "session") surSessionPerdue(err.message);
    return err instanceof ErreurCentrale ? err.message : "Erreur inattendue.";
  };
  const dessiner = (info = "", erreur = "") => {
    if (!estEcranCourant(numero)) return;
    const vues = (pieces ?? []).filter((p) => p.statut !== "valid");
    app.innerHTML = `
      <div class="ecran">
        <div class="barre"><button class="barre__retour" id="retour">← Dossiers</button><div class="barre__titre">Pièces à renouveler</div></div>
        <div class="corps">
          ${info ? `<div class="info">${echapper(info)}</div>` : ""}
          ${erreur ? `<div class="erreur">${echapper(erreur)}</div>` : ""}
          ${pieces === null ? (erreur ? "" : `<div class="compteur">Chargement…</div>`) : vues.length === 0 ? `<div class="vide"><div class="vide__titre">Toutes les pièces sont à jour</div></div>` : ""}
          ${vues.map((p) => `
            <form class="bloc" data-piece="${p.id}">
              <div class="carte__titre">${echapper(p.client)}</div>
              <div class="client__meta" style="margin-bottom:10px;">${echapper(p.type)} · ${PIECE[p.statut]}${p.expire ? ` le ${jour(p.expire)}` : ""}</div>
              <label class="champ" for="em-${p.id}">Nouvelle pièce émise le</label><input class="saisie" id="em-${p.id}" name="emise" type="date" required />
              <label class="champ" for="ex-${p.id}">Valable jusqu'au</label><input class="saisie" id="ex-${p.id}" name="expire" type="date" required />
              <button class="btn btn--primaire">J'ai vu l'original, enregistrer</button>
            </form>`).join("")}
        </div>
      </div>`;
    app.querySelector("#retour")!.addEventListener("click", retour);
    app.querySelectorAll<HTMLFormElement>("[data-piece]").forEach((f) =>
      f.addEventListener("submit", (e) => {
        e.preventDefault();
        const valeur = (n: string) => (f.elements.namedItem(n) as HTMLInputElement).value;
        f.querySelector("button")!.disabled = true;
        renouvelerPiece(Number(f.dataset.piece), valeur("emise"), valeur("expire"))
          .then(chargerPieces)
          .then((p) => {
            pieces = p;
            dessiner("Pièce renouvelée, inscrite au journal à votre nom.");
          })
          .catch((err: unknown) => dessiner("", message(err)));
      }),
    );
  };
  dessiner();
  chargerPieces().then((p) => { pieces = p; dessiner(); }, (err: unknown) => dessiner("", message(err)));
}
