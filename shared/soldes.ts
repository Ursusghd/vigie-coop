// Solde comptable des seuls comptes fournis par la fiche centrale. Jamais
// d'addition entre devises ni de conversion du solde en montant disponible.
type Compte = { numero: string; devise: string; solde: number; statut: string };

export function centiemesParDevise(comptes: Compte[]): Map<string, bigint> | string {
  const totaux = new Map<string, bigint>();
  const numeros = new Map<string, string>();
  for (const compte of comptes) {
    const numero = compte.numero?.trim();
    const devise = compte.devise?.trim().toUpperCase();
    const valeur = String(compte.solde);
    const cle = [devise, valeur, compte.statut].join("|");
    if (!numero || !/^[A-Z]{3}$/.test(devise ?? "") || !compte.statut ||
        (numeros.has(numero) && numeros.get(numero) !== cle)) {
      return "Consolidation impossible · vérifier les comptes";
    }
    if (numeros.has(numero)) continue;
    numeros.set(numero, cle);
    if (compte.statut === "closed") continue;
    if (!/^-?\d+(\.\d{1,2})?$/.test(valeur) || Math.abs(Number(valeur)) > Number.MAX_SAFE_INTEGER / 100) {
      return "Consolidation impossible · vérifier les soldes";
    }
    const [entier, fraction = ""] = valeur.replace("-", "").split(".");
    const centiemes = BigInt(entier + fraction.padEnd(2, "0")) * (valeur.startsWith("-") ? -1n : 1n);
    totaux.set(devise, (totaux.get(devise) ?? 0n) + centiemes);
  }
  return totaux;
}

export function soldesParDevise(comptes: Compte[]): string[] {
  const totaux = centiemesParDevise(comptes);
  if (typeof totaux === "string") return [totaux];
  return [...totaux].sort(([a], [b]) => a.localeCompare(b)).map(([devise, total]) => {
    const absolu = total < 0n ? -total : total;
    const entier = (absolu / 100n).toLocaleString("fr-FR");
    const reste = absolu % 100n;
    return `${total < 0n ? "−" : ""}${entier}${reste ? "," + String(reste).padStart(2,"0") : ""} ${devise === "XOF" ? "FCFA" : devise}`;
  });
}
