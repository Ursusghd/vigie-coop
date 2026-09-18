import { alertes } from "../../data/mock";
import { clientParAlerteId } from "../../data/clients";
import { alerteCourante } from "../../selection";
import { navigate } from "../../router";
import { genererSchemaFlux } from "../../components/schema-flux";

// Rapport écrit motivé exigé par l'article 21 de la loi 2024-01.
// Le texte est produit par gabarit à partir des faits déjà établis, jamais par
// un modèle de langage : une déclaration transmise aux autorités doit être
// reproductible à l'identique et vérifiable ligne à ligne.

function formaterFCFA(montant: number): string {
  return `${montant.toLocaleString("fr-FR")} FCFA`;
}

function redigerExpose(alerteId: string): string {
  const alerte = alertes.find((a) => a.id === alerteId);
  const client = clientParAlerteId(alerteId);
  if (!alerte || !client) return "";

  const operations = client.transactions.filter((t) => alerte.transactionIds.includes(t.id));
  const total = operations.reduce((somme, t) => somme + t.somme, 0);
  const montants = operations.map((t) => t.somme);
  const min = Math.min(...montants);
  const max = Math.max(...montants);

  const phrases = [
    `${client.nom} ${client.prenoms}, né le ${client.dateNaissance} à ${client.lieuNaissance}, de nationalité ${client.nationalite.toLowerCase()}, titulaire du ou des comptes ${client.comptes.join(" et ")}, est en relation d'affaires avec l'institution depuis le ${client.dateEntreeRelation}.`,
    operations.length > 0
      ? `Du ${operations[0].dateHeure} au ${operations[operations.length - 1].dateHeure}, ${operations.length} opérations ont été enregistrées, d'un montant unitaire compris entre ${formaterFCFA(min)} et ${formaterFCFA(max)}, pour un cumul de ${formaterFCFA(total)}.`
      : "",
    `Le profil de la relation d'affaires établit pour ce client un montant habituel de ${formaterFCFA(client.profil.seuilActuel)} par opération, pour un revenu mensuel déclaré de ${formaterFCFA(client.profil.revenuDeclare)}.`,
    alerte.explication,
    `L'analyse de l'institution retient : ${alerte.fondement}`,
  ];

  return phrases.filter(Boolean).join("\n\n");
}

export function renderDeclaration(container: HTMLElement) {
  const alerteId = alerteCourante();
  const alerte = alerteId ? alertes.find((a) => a.id === alerteId) : undefined;
  const client = alerteId ? clientParAlerteId(alerteId) : undefined;

  if (!alerte || !client) {
    container.innerHTML = `<div class="empty"><div class="empty__title">Aucune alerte sélectionnée</div>
      <button class="btn" id="retour">Retour aux alertes</button></div>`;
    container.querySelector("#retour")?.addEventListener("click", () => navigate("/alertes"));
    return;
  }

  let transmise = false;
  const operations = client.transactions.filter((t) => alerte.transactionIds.includes(t.id));
  const schemaFlux = genererSchemaFlux(client.reseau);

  function dessiner() {
    container.innerHTML = `
      <button class="lien back-link" id="retour-alerte">← Dossier d'alerte</button>

      <div class="content__header">
        <div class="content__title">
          <span class="content__eyebrow">Conformité</span>
          <h1>Déclaration d'opération suspecte</h1>
          <p class="content__subtitle">Projet établi automatiquement à partir des faits du dossier. À relire et à valider avant transmission à la CENTIF.</p>
        </div>
      </div>

      <div class="alerte-inline">
        <div class="alerte-inline__titre">Document non transmis</div>
        <div>La responsabilité de la déclaration reste celle de l'agent de conformité. Le texte ci-dessous est un projet, aucune transmission n'a lieu sans votre validation.</div>
      </div>

      <div class="declaration-grid">
        <div>
          <section class="surface">
            <div class="surface__header">
              <div><div class="surface__title">Exposé des motifs</div><div class="surface__meta">Rubrique obligatoire, article 21</div></div>
            </div>
            <div class="surface__body">
              <textarea class="declaration-texte" id="expose" rows="16">${redigerExpose(alerte!.id)}</textarea>
              <p class="fiche__aide">Vous pouvez corriger ou compléter ce texte. Toute modification est conservée avec le dossier.</p>
            </div>
          </section>

          <section class="surface">
            <div class="surface__header">
              <div><div class="surface__title">Opérations déclarées</div><div class="surface__meta">${operations.length} opération${operations.length > 1 ? "s" : ""}</div></div>
            </div>
            <div class="surface__body surface__body--flush">
              <table class="table">
                <thead><tr><th>Date et heure</th><th>Compte</th><th>Type</th><th>Mandataire</th><th>Montant</th></tr></thead>
                <tbody>
                  ${operations
                    .map(
                      (t) => `<tr>
                        <td>${t.dateHeure}</td><td>${t.compteOperant}</td><td>${t.type}</td>
                        <td>${t.mandataire ?? "Titulaire"}</td><td class="montant">${formaterFCFA(t.somme)}</td>
                      </tr>`
                    )
                    .join("")}
                </tbody>
              </table>
            </div>
          </section>

          ${
            schemaFlux
              ? `<section class="surface">
                  <div class="surface__header">
                    <div><div class="surface__title">Schéma du flux financier</div><div class="surface__meta">Pièce jointe · portion à l'origine de l'alerte</div></div>
                  </div>
                  <div class="surface__body">
                    ${schemaFlux}
                    <p class="fiche__aide">Montants tels qu'enregistrés dans le dossier. Schéma statique, reproductible à l'identique à chaque génération.</p>
                  </div>
                </section>`
              : ""
          }
        </div>

        <aside class="declaration-side">
          <section class="surface">
            <div class="surface__header"><div class="surface__title">Rubriques du formulaire</div></div>
            <div class="surface__body">
              <ul class="quick-list">
                ${[
                  ["Institution déclarante", "Rempli automatiquement"],
                  ["Personne concernée", `${client!.nom} ${client!.prenoms}`],
                  ["Comptes visés", client!.comptes.join(" · ")],
                  ["Opérations", `${operations.length} reprises`],
                  ["Exposé des motifs", "Rédigé, à relire"],
                  ["Pièces jointes", "Pièces du dossier et schéma du réseau"],
                ]
                  .map(
                    ([libelle, valeur], i) => `
                  <li class="quick-list__item">
                    <span class="quick-list__mark">${i + 1}</span>
                    <div><div class="quick-list__title">${libelle}</div><div class="quick-list__text">${valeur}</div></div>
                  </li>`
                  )
                  .join("")}
              </ul>
            </div>
          </section>

          <section class="surface">
            <div class="surface__header"><div class="surface__title">Fondement légal</div></div>
            <div class="surface__body">
              <div class="field-grid" style="grid-template-columns: 1fr;">
                <div class="field"><span class="field__label">Loi 2024-01, article 21</span><span class="field__value">Rapport confidentiel écrit comportant l'analyse de l'institution</span></div>
                <div class="field"><span class="field__label">Loi 2024-01, article 23</span><span class="field__value">Conservation dix ans de l'analyse réalisée</span></div>
                <div class="field"><span class="field__label">Loi 2024-01, article 25</span><span class="field__value">Interdiction d'informer la personne concernée</span></div>
              </div>
            </div>
          </section>
        </aside>
      </div>

      <div class="fiche__bas">
        ${
          transmise
            ? `<p class="fiche__ok">Déclaration transmise à la CENTIF, horodatée et conservée avec le dossier.</p>
               <button class="btn btn--sm" id="retour-liste">Retour aux alertes</button>`
            : `<p class="fiche__aide">Relisez l'exposé avant transmission. Le document part vers la CENTIF et ne peut plus être modifié ensuite.</p>
               <div style="display:flex; gap: var(--space-3);">
                 <button class="btn btn--sm" id="brouillon">Enregistrer le brouillon</button>
                 <button class="btn btn--primary" id="transmettre">Valider et transmettre</button>
               </div>`
        }
      </div>
    `;

    container.querySelector("#retour-alerte")?.addEventListener("click", () => navigate("/alerte"));
    container.querySelector("#retour-liste")?.addEventListener("click", () => navigate("/alertes"));
    container.querySelector("#brouillon")?.addEventListener("click", () => {
      const bouton = container.querySelector<HTMLButtonElement>("#brouillon")!;
      bouton.textContent = "Brouillon enregistré";
      bouton.disabled = true;
    });
    container.querySelector("#transmettre")?.addEventListener("click", () => {
      transmise = true;
      dessiner();
    });
  }

  dessiner();
}
