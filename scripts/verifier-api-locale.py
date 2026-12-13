"""Recette de lecture sur le poste local. Aucun contenu métier affiché."""
import getpass
import http.client
import json
import sys

def verifier(condition, message):
    if not condition:
        raise SystemExit("ÉCHEC — " + message)

def lire(route, attendu, jeton=None):
    client = http.client.HTTPConnection("127.0.0.1", 4737, timeout=5)
    try:
        entetes = {} if jeton is None else {"x-vigie-token": jeton}
        client.request("GET", route, headers=entetes)
        reponse = client.getresponse()
        verifier(reponse.status == attendu, f"{route} HTTP {reponse.status}, attendu {attendu}")
        if route == "/api/sanctions":
            verifier(reponse.getheader("Cache-Control") == "no-store", "cache non désactivé")
        verifier(reponse.getheader("Content-Type", "").startswith("application/json"), "type JSON attendu")
        contenu = json.loads(reponse.read())
        print(f"OK — GET {route} HTTP {attendu}")
        return contenu
    except (OSError, http.client.HTTPException, ValueError):
        raise SystemExit("ÉCHEC — vérifier le poste, le port 4737 et la réponse JSON") from None
    finally:
        client.close()

def main():
    verifier(lire("/api/sante", 200) == {"application": "VIGIE-Coop", "statut": "ok"}, "santé")
    verifier(bool(lire("/api/sanctions", 401).get("erreur")), "erreur attendue sans jeton")
    verifier(bool(lire("/api/sanctions", 401, "invalide").get("erreur")), "erreur attendue avec jeton invalide")
    verifier(sys.stdin.isatty(), "lancer dans un terminal interactif pour la saisie masquée")
    jeton = getpass.getpass("Jeton du poste de recette : ").strip()
    verifier(len(jeton) == 64 and all(c in "0123456789abcdefABCDEF" for c in jeton), "format du jeton")
    lignes = lire("/api/sanctions", 200, jeton)
    verifier(isinstance(lignes, list), "tableau attendu")
    verifier(all(isinstance(r, dict) and r.get("typeListe") == "sanction"
                 and "decision" in r and r["decision"] is None for r in lignes), "filtrage des sanctions")
    print(f"Sanctions en attente reçues : {len(lignes)}")
    if not lignes:
        print("À rejouer avec une sanction en attente pour démontrer le filtrage.")

if __name__ == "__main__":
    main()
