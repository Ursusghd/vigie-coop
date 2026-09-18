import type { Reseau, LienReseau } from "../data/clients";

// Disposition radiale déterministe : le client sélectionné au centre, ses liens
// directs sur un premier cercle, les liens de second niveau sur un cercle plus
// large. Pas de simulation physique (force-directed) : le graphe doit rendre
// exactement la même image à chaque ouverture, ce qui compte pour un outil que
// l'on doit pouvoir comparer et défendre devant un auditeur.
//
// Deux couches de lecture :
//   - les liens juridiques (mandat, personne morale) en trait plein ;
//   - les liens transactionnels en trait pointillé, orientés et animés.
// Seuls les seconds portent une animation de flux, parce qu'eux seuls
// représentent une circulation réelle de fonds.

interface OptionsReseau {
  surligner?: boolean; // ouverture depuis une alerte : la portion concernée ressort
  modePreuve?: boolean; // n'affiche que les liens juridiquement établis
}

interface NoeudPositionne {
  id: string;
  nom: string;
  compte?: string;
  concerne: boolean;
  estCentre: boolean;
  estCompte: boolean;
  degre: number;
  profondeur: number;
  rayon: number;
  x: number;
  y: number;
}

interface AretePositionnee {
  d: string;
  longueur: number;
  milieuX: number;
  milieuY: number;
  concerne: boolean;
  estFlux: boolean;
  label: string;
}

const COURBURE = 0.13;

const FAMILLES_JURIDIQUES = new Set(["mandat", "personne_morale"]);

function echapper(texte: string): string {
  return texte.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

interface Geometrie {
  largeur: number;
  hauteur: number;
  centreX: number;
  centreY: number;
  rayonX1: number;
  rayonY1: number;
  rayonX2: number;
  rayonY2: number;
}

/** Disposition elliptique et non circulaire : la fenêtre d'un poste de travail
 *  est large et peu haute. Un cadre carré laissait deux tiers de la largeur
 *  vides et réduisait d'autant la taille du texte. Le cadre s'agrandit par
 *  ailleurs avec le nombre d'entités. */
function geometrie(nbNiveau1: number, nbNiveau2: number): Geometrie {
  // Sans second niveau, les relations directes occupent l'ellipse extérieure :
  // sinon le graphe se tasse au centre et laisse le cadre aux deux tiers vide.
  const sansNiveau2 = nbNiveau2 === 0;
  const rayonY2 = sansNiveau2
    ? Math.max(150, Math.min(110 + nbNiveau1 * 10, 250))
    : Math.max(190, Math.min(150 + nbNiveau2 * 8, 290));
  const rayonX2 = rayonY2 * 1.62;
  const facteur = sansNiveau2 ? 1 : 0.48;
  const rayonY1 = sansNiveau2 ? rayonY2 : Math.max(92, rayonY2 * facteur);
  const rayonX1 = rayonX2 * facteur;
  const margeX = 105; // place pour les pastilles de nom
  const margeY = 58;
  const largeur = Math.round((rayonX2 + margeX) * 2);
  const hauteur = Math.round((rayonY2 + margeY) * 2);
  return {
    largeur,
    hauteur,
    centreX: largeur / 2,
    centreY: hauteur / 2,
    rayonX1: nbNiveau1 > 0 ? rayonX1 : 0,
    rayonY1: nbNiveau1 > 0 ? rayonY1 : 0,
    rayonX2,
    rayonY2,
  };
}

function disposer(reseau: Reseau, centreId: string, liens: LienReseau[]) {
  const profondeur = new Map<string, number>();
  const parent = new Map<string, string>();
  const adjacence = new Map<string, string[]>();
  const degre = new Map<string, number>();

  for (const lien of liens) {
    if (!adjacence.has(lien.source)) adjacence.set(lien.source, []);
    if (!adjacence.has(lien.cible)) adjacence.set(lien.cible, []);
    adjacence.get(lien.source)!.push(lien.cible);
    adjacence.get(lien.cible)!.push(lien.source);
    degre.set(lien.source, (degre.get(lien.source) ?? 0) + 1);
    degre.set(lien.cible, (degre.get(lien.cible) ?? 0) + 1);
  }

  profondeur.set(centreId, 0);
  const file = [centreId];
  while (file.length > 0) {
    const courant = file.shift()!;
    const d = profondeur.get(courant)!;
    for (const voisin of adjacence.get(courant) ?? []) {
      if (!profondeur.has(voisin)) {
        profondeur.set(voisin, d + 1);
        parent.set(voisin, courant);
        file.push(voisin);
      }
    }
  }

  const niveau1: string[] = [];
  const niveau2: string[] = [];
  profondeur.forEach((d, id) => {
    if (d === 1) niveau1.push(id);
    else if (d >= 2) niveau2.push(id);
  });

  const geo = geometrie(niveau1.length, niveau2.length);
  const positions = new Map<string, { x: number; y: number }>();
  positions.set(centreId, { x: geo.centreX, y: geo.centreY });

  // Chaque noeud de premier niveau reçoit un secteur angulaire proportionnel au
  // nombre d'entités qu'il porte. Ses propres liens sont placés dans ce secteur,
  // et non répartis sur tout le cercle : les branches restent lisibles et les
  // arêtes ne traversent plus le centre.
  const enfants = new Map<string, string[]>();
  niveau2.forEach((id) => {
    const p = parent.get(id);
    if (!p) return;
    if (!enfants.has(p)) enfants.set(p, []);
    enfants.get(p)!.push(id);
  });

  const poids = niveau1.map((id) => Math.max(1, enfants.get(id)?.length ?? 0));
  const total = poids.reduce((a, b) => a + b, 0) || 1;

  let angle = -Math.PI / 2;
  niveau1.forEach((id, i) => {
    const ouverture = (2 * Math.PI * poids[i]) / total;
    const milieu = angle + ouverture / 2;
    positions.set(id, {
      x: geo.centreX + geo.rayonX1 * Math.cos(milieu),
      y: geo.centreY + geo.rayonY1 * Math.sin(milieu),
    });

    const fils = enfants.get(id) ?? [];
    if (fils.length > 0) {
      const marge = ouverture * 0.12;
      const debut = angle + marge;
      const utile = ouverture - marge * 2;
      fils.forEach((filsId, j) => {
        const a = fils.length === 1 ? milieu : debut + (utile * j) / (fils.length - 1);
        positions.set(filsId, {
          x: geo.centreX + geo.rayonX2 * Math.cos(a),
          y: geo.centreY + geo.rayonY2 * Math.sin(a),
        });
      });
    }
    angle += ouverture;
  });

  const noeuds: NoeudPositionne[] = reseau.noeuds
    .filter((n) => positions.has(n.id))
    .map((n) => {
      const estCentre = n.id === centreId;
      const d = degre.get(n.id) ?? 0;
      // La taille traduit le nombre de liens : un mandataire qui concentre les
      // procurations ressort visuellement, c'est exactement l'anomalie cherchée.
      const rayon = estCentre ? 30 : Math.min(13 + d * 2.2, 30);
      return {
        id: n.id,
        nom: n.nom,
        compte: n.compte,
        concerne: n.concerne,
        estCentre,
        estCompte: (n.type ?? "personne") === "compte",
        degre: d,
        profondeur: profondeur.get(n.id) ?? 0,
        rayon,
        ...positions.get(n.id)!,
      };
    });

  const parId = new Map(noeuds.map((n) => [n.id, n]));

  const aretes: AretePositionnee[] = liens
    .filter((l) => parId.has(l.source) && parId.has(l.cible))
    .map((l) => {
      const a = parId.get(l.source)!;
      const b = parId.get(l.cible)!;
      const dx = b.x - a.x;
      const dy = b.y - a.y;
      const distance = Math.hypot(dx, dy) || 1;

      const ux = dx / distance;
      const uy = dy / distance;
      const x1 = a.x + ux * (a.rayon + 3);
      const y1 = a.y + uy * (a.rayon + 3);
      const x2 = b.x - ux * (b.rayon + 8);
      const y2 = b.y - uy * (b.rayon + 8);

      const cx = (x1 + x2) / 2 - (y2 - y1) * COURBURE;
      const cy = (y1 + y2) / 2 + (x2 - x1) * COURBURE;

      return {
        d: `M ${x1.toFixed(1)} ${y1.toFixed(1)} Q ${cx.toFixed(1)} ${cy.toFixed(1)} ${x2.toFixed(1)} ${y2.toFixed(1)}`,
        longueur: Math.round(distance * 1.1),
        milieuX: 0.25 * x1 + 0.5 * cx + 0.25 * x2 - (y2 - y1) * 0.06,
        milieuY: 0.25 * y1 + 0.5 * cy + 0.25 * y2 + (x2 - x1) * 0.06,
        concerne: l.concerne,
        estFlux: l.famille === "transactionnel",
        label: l.label,
      };
    });

  return { noeuds, aretes, geo };
}

export function rendreReseau(
  reseau: Reseau,
  centreId: string,
  options: OptionsReseau | boolean = {}
): string {
  const { surligner = false, modePreuve = false } =
    typeof options === "boolean" ? { surligner: options, modePreuve: false } : options;

  const liens = modePreuve ? reseau.liens.filter((l) => FAMILLES_JURIDIQUES.has(l.famille)) : reseau.liens;

  if (reseau.noeuds.length <= 1 || liens.length === 0) {
    return `<div class="empty compact"><div class="empty__title">Aucun lien de réseau enregistré</div></div>`;
  }

  const { noeuds, aretes, geo } = disposer(reseau, centreId, liens);

  const guides = `
    <ellipse class="reseau__guide" cx="${geo.centreX}" cy="${geo.centreY}" rx="${geo.rayonX1.toFixed(0)}" ry="${geo.rayonY1.toFixed(0)}" />
    <ellipse class="reseau__guide" cx="${geo.centreX}" cy="${geo.centreY}" rx="${geo.rayonX2.toFixed(0)}" ry="${geo.rayonY2.toFixed(0)}" />
  `;

  const aretesSvg = aretes
    .map((a, i) => {
      const classes = ["reseau__lien"];
      if (a.estFlux) classes.push("reseau__lien--flux");
      if (surligner && a.concerne) classes.push("reseau__lien--concerne");
      if (surligner && !a.concerne) classes.push("reseau__lien--estompe");

      const marqueur = a.estFlux
        ? ` marker-end="url(#fleche${surligner && a.concerne ? "-concerne" : ""})"`
        : "";

      return `<path d="${a.d}" class="${classes.join(" ")}"${marqueur}
        style="--longueur: ${a.longueur}; --retard: ${(i * 55).toFixed(0)}ms"><title>${echapper(a.label)}</title></path>`;
    })
    .join("");

  // Aucun montant n'est posé sur le graphe : les pastilles coupaient les arêtes
  // et masquaient la structure, qui est ce que le graphe doit donner à voir.
  // Les montants restent lisibles au survol de chaque lien et dans le tableau
  // « Lecture des mouvements » sous le graphe.

  const noeudsSvg = noeuds
    .map((n, i) => {
      const classes = ["reseau__noeud"];
      if (n.estCentre) classes.push("reseau__noeud--centre");
      else if (surligner && n.concerne) classes.push("reseau__noeud--concerne");
      else if (surligner && !n.concerne) classes.push("reseau__noeud--estompe");
      if (n.estCompte) classes.push("reseau__noeud--compte");

      const halo =
        n.estCentre || (surligner && n.concerne)
          ? `<circle class="reseau__halo" cx="${n.x.toFixed(1)}" cy="${n.y.toFixed(1)}" r="${n.rayon + 9}" />`
          : "";

      const forme = n.estCompte
        ? `<rect class="reseau__forme" x="${(n.x - n.rayon).toFixed(1)}" y="${(n.y - n.rayon).toFixed(1)}"
             width="${(n.rayon * 2).toFixed(1)}" height="${(n.rayon * 2).toFixed(1)}" rx="7" />`
        : `<circle class="reseau__forme" cx="${n.x.toFixed(1)}" cy="${n.y.toFixed(1)}" r="${n.rayon.toFixed(1)}" />`;

      // On identifie toujours une personne par son nom. Le numéro de compte
      // vient en second, sous le nom : un agent raisonne sur des personnes.
      const trop = noeuds.length > 16 && n.profondeur >= 2 && !(surligner && n.concerne);
      const largeur = Math.max(n.nom.length, (n.compte ?? "").length + 2) * 6.4 + 18;
      const yNom = n.y + n.rayon + 19;
      const hauteur = n.compte ? 32 : 19;
      const etiquette = trop
        ? ""
        : `<rect class="reseau__pastille" x="${(n.x - largeur / 2).toFixed(1)}" y="${(yNom - 13).toFixed(1)}"
             width="${largeur.toFixed(1)}" height="${hauteur}" rx="9" />
           <text x="${n.x.toFixed(1)}" y="${yNom.toFixed(1)}" text-anchor="middle">${echapper(n.nom)}</text>
           ${n.compte ? `<text class="reseau__compte" x="${n.x.toFixed(1)}" y="${(yNom + 12).toFixed(1)}" text-anchor="middle">${echapper(n.compte)}</text>` : ""}`;

      return `
        <g class="${classes.join(" ")}" style="--retard: ${(120 + i * 70).toFixed(0)}ms"
           data-noeud="${n.id}" role="button" tabindex="0">
          <title>${echapper(n.nom)}${n.compte ? ` (${echapper(n.compte)})` : ""}, ${n.degre} lien${n.degre > 1 ? "s" : ""}</title>
          ${halo}
          ${forme}
          ${etiquette}
        </g>
      `;
    })
    .join("");

  return `
    <svg viewBox="0 0 ${geo.largeur} ${geo.hauteur}" class="reseau__svg" role="img"
      aria-label="Graphe du réseau du client, ${noeuds.length} entités et ${aretes.length} liens">
      <defs>
        <marker id="fleche" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="5" markerHeight="5" orient="auto-start-reverse">
          <path d="M 0 0 L 10 5 L 0 10 z" class="reseau__fleche" />
        </marker>
        <marker id="fleche-concerne" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="5" markerHeight="5" orient="auto-start-reverse">
          <path d="M 0 0 L 10 5 L 0 10 z" class="reseau__fleche reseau__fleche--concerne" />
        </marker>
      </defs>
      ${guides}
      ${aretesSvg}
      ${noeudsSvg}
    </svg>
  `;
}

// --- Lecture du graphe en clair ---------------------------------------------
// Gabarits paramétrés, sans modèle de langage : l'explication doit être
// reproductible à l'identique et vérifiable ligne à ligne par un auditeur.

function formaterFCFA(montant: number): string {
  return `${montant.toString().replace(/\B(?=(\d{3})+(?!\d))/g, " ")} FCFA`;
}

function nombreDepuisLabel(label: string): number {
  const nettoye = label.replace(/\s/g, "").replace(",", ".").toUpperCase();
  const valeur = parseFloat(nettoye);
  if (Number.isNaN(valeur)) return 0;
  return nettoye.includes("M") ? Math.round(valeur * 1_000_000) : Math.round(valeur);
}

/** Analyse des mouvements portés par le graphe, affichée sous celui-ci. */
export function analyserReseau(reseau: Reseau): string {
  const parId = new Map(reseau.noeuds.map((n) => [n.id, n]));
  const nom = (id: string) => {
    const n = parId.get(id);
    if (!n) return id;
    return n.compte ? `${n.nom} (${n.compte})` : n.nom;
  };

  const flux = reseau.liens.filter((l) => l.famille === "transactionnel");
  if (flux.length === 0) {
    return `<p class="analyse__vide">Aucun mouvement de fonds n'est rattaché à ce réseau. Les liens affichés
      sont uniquement des liens juridiques déclarés.</p>`;
  }

  // Le cumul ne doit jamais additionner les étapes successives d'un même
  // transit : l'argent collecté puis reversé serait compté deux fois et
  // gonflerait artificiellement le montant porté dans une déclaration.
  const fluxConcernes = flux.filter((l) => l.concerne);
  const retenus = fluxConcernes.length > 0 ? fluxConcernes : flux;

  const receptions = new Map<string, number>();
  retenus.forEach((l) => receptions.set(l.cible, (receptions.get(l.cible) ?? 0) + 1));
  const [pivotId, nbVersPivot] = [...receptions.entries()].sort((a, b) => b[1] - a[1])[0];

  const versPivot = retenus.filter((l) => l.cible === pivotId);
  const montantCollecte = versPivot.reduce((somme, l) => somme + nombreDepuisLabel(l.label), 0);
  const reversements = retenus.filter((l) => l.source === pivotId);
  const montantReverse = reversements.reduce((somme, l) => somme + nombreDepuisLabel(l.label), 0);

  const lignes = flux
    .map(
      (l) => `<tr>
        <td>${echapper(nom(l.source))}</td>
        <td class="analyse__fleche">vers</td>
        <td>${echapper(nom(l.cible))}</td>
        <td class="montant">${echapper(l.label)}</td>
      </tr>`
    )
    .join("");

  // La qualification ne dépend pas de la forme du graphe mais de ce que le
  // moteur a réellement retenu. Sans élément marqué concerné, l'analyse reste
  // strictement factuelle : un commerçant qui encaisse deux clients dans la
  // journée ne doit jamais se voir décrire comme un schéma de collecte.
  let synthese: string;
  if (fluxConcernes.length === 0) {
    const total = flux.reduce((somme, l) => somme + nombreDepuisLabel(l.label), 0);
    synthese = `Le graphe porte ${flux.length} mouvement${flux.length > 1 ? "s" : ""} de fonds, pour un
      total de ${formaterFCFA(total)}. Aucun de ces mouvements n'est rattaché à une alerte en cours :
      ils sont présentés pour la connaissance de la relation d'affaires, sans qualification
      particulière.`;
  } else if (nbVersPivot > 1) {
    synthese = `${nbVersPivot} versements retenus par l'alerte convergent vers
      ${echapper(nom(pivotId))}, pour un montant collecté de ${formaterFCFA(montantCollecte)}${
        montantReverse > 0
          ? `, dont ${formaterFCFA(montantReverse)} reversés ensuite vers ${echapper(nom(reversements[0].cible))}`
          : ""
      }. Cette concentration de dépôts sur un même bénéficiaire, alors qu'aucun lien familial n'est
      déclaré entre les déposants, correspond au motif de collecte retenu par le moteur.`;
  } else {
    synthese = `${fluxConcernes.length} mouvement${fluxConcernes.length > 1 ? "s" : ""} retenu${fluxConcernes.length > 1 ? "s" : ""}
      par l'alerte, pour un montant de ${formaterFCFA(montantCollecte)}.`;
  }

  return `
    <p class="analyse__synthese">${synthese}</p>
    <table class="table analyse__table">
      <thead><tr><th>Origine</th><th></th><th>Destination</th><th>Montant</th></tr></thead>
      <tbody>${lignes}</tbody>
    </table>
    <p class="analyse__note">Montants repris des opérations enregistrées. Chaque ligne correspond à
      un lien affiché sur le graphe.</p>
  `;
}

/** Branche la sélection d'un noeud. À appeler après insertion du graphe. */
export function brancherReseau(container: HTMLElement, onSelection: (id: string) => void) {
  container.querySelectorAll<SVGGElement>("[data-noeud]").forEach((groupe) => {
    const id = groupe.dataset.noeud!;
    groupe.addEventListener("click", () => onSelection(id));
    groupe.addEventListener("keydown", (e) => {
      if ((e as KeyboardEvent).key === "Enter" || (e as KeyboardEvent).key === " ") {
        e.preventDefault();
        onSelection(id);
      }
    });
  });
}

/** Fiche courte d'une entité du réseau, affichée à la sélection d'un noeud. */
export function detailNoeud(reseau: Reseau, id: string, centreId: string): string {
  const noeud = reseau.noeuds.find((n) => n.id === id);
  if (!noeud) return "";

  const liens = reseau.liens.filter((l) => l.source === id || l.cible === id);
  const mandats = liens.filter((l) => l.famille === "mandat");
  const flux = liens.filter((l) => l.famille === "transactionnel");
  const recus = flux.filter((l) => l.cible === id);
  const emis = flux.filter((l) => l.source === id);

  const champ = (libelle: string, valeur: string) =>
    `<div class="field"><span class="field__label">${libelle}</span><span class="field__value">${valeur}</span></div>`;

  return `
    <div class="noeud-detail__entete">
      <div>
        <div class="noeud-detail__nom">${echapper(noeud.nom)}</div>
        <div class="noeud-detail__meta">${noeud.compte ? echapper(noeud.compte) : "Aucun compte rattaché"}</div>
      </div>
      ${noeud.concerne ? `<span class="severity severity--critique"><span class="severity__mark">■</span>CONCERNÉ</span>` : ""}
    </div>
    <div class="field-grid">
      ${champ("Rôle dans le réseau", noeud.role ?? (id === centreId ? "Titulaire étudié" : "Relation déclarée"))}
      ${noeud.npi ? champ("Identifiant NPI", echapper(noeud.npi)) : ""}
      ${noeud.solde !== undefined ? champ("Solde", formaterFCFA(noeud.solde)) : ""}
      ${noeud.operations !== undefined ? champ("Opérations enregistrées", `${noeud.operations}`) : ""}
      ${champ("Liens de mandat", `${mandats.length}`)}
      ${champ("Versements reçus", `${recus.length}`)}
      ${champ("Versements émis", `${emis.length}`)}
    </div>
  `;
}
