"""Contrôle SQLite isolé des requêtes de retrait. Ne remplace pas cargo test."""
import re
import sqlite3
import unittest
from pathlib import Path

RACINE = Path(__file__).resolve().parents[1] / "desktop/src-tauri"
CODE = (RACINE / "src/profilage.rs").read_text(encoding="utf-8")
REQUETES = re.findall(r'"((?:SELECT |WITH |UPDATE |CREATE VIEW |INSERT INTO )[^"]+)"', CODE)


def requete(debut):
    candidats = [r for r in REQUETES if r.startswith(debut)]
    if len(candidats) != 1:
        raise ValueError(f"Requête non unique ou absente : {debut}")
    return candidats[0]


class Profilage(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.addCleanup(self.db.close)
        self.db.execute("PRAGMA foreign_keys = ON")
        for version in ("009", "011", "012", "013"):
            fichier = next((RACINE / "migrations").glob(version + "_*.sql"))
            self.db.executescript(fichier.read_text(encoding="utf-8"))
        self.db.execute("""INSERT INTO profil_clients(id,nom,prenoms,date_ouverture_compte,date_derniere_maj)
                           VALUES ('c','TEST','Fictif','2025-01-01',CURRENT_TIMESTAMP)""")
        self.db.execute("""INSERT INTO profil_transactions
                        (id,client_id,horodatage,canal,type_operation,montant,ville,mois_relatif)
                        VALUES ('t','c','2026-09-01','guichet','depot',150000,'Test',21)""")
        self.db.execute("""INSERT INTO profil_alertes
                        (id,client_id,transaction_id,type_alerte,etage,motif,detecte_le,statut)
                        VALUES ('a','c','t','depassement_montant','comportemental','Exemple',CURRENT_TIMESTAMP,'traitee')""")
        self.db.execute("ALTER TABLE profil_transactions ADD COLUMN hors_profil INTEGER NOT NULL DEFAULT 0")
        self.db.execute(requete("CREATE VIEW IF NOT EXISTS profil_operations_actives"))
        self.db.commit()

    def actives(self):
        return self.db.execute("SELECT count(*) FROM profil_operations_actives").fetchone()[0]

    def test_retrait_et_retablissement(self):
        self.assertEqual(self.actives(), 1)
        retirer = requete("UPDATE profil_transactions SET hors_profil")
        self.assertEqual(self.db.execute(retirer, ("t",)).rowcount, 1)
        self.assertEqual(self.db.execute(retirer, ("t",)).rowcount, 0)
        self.assertEqual(self.actives(), 0)
        historique = [r for r in REQUETES if "Motif historique" in r]
        self.assertEqual(len(historique), 2)
        for sql in historique:
            ligne = self.db.execute(sql, ("c",) if "?1" in sql else ()).fetchone()
            self.assertIn("Motif historique", ligne[6])
            self.assertEqual(ligne[9], "traitee")
        self.db.execute(requete("INSERT INTO profil_transactions"), (
            "t", "c", "2026-09-01", "guichet", "depot", 150000, "Test", None, None))
        self.assertEqual(self.actives(), 1)
        self.assertEqual(self.db.execute("PRAGMA foreign_key_check").fetchall(), [])

    def test_requetes_calcul_et_rollback(self):
        lectures = [r for r in REQUETES if "FROM profil_operations_actives" in r]
        self.assertEqual(len(lectures), 7)
        for sql in lectures:
            n = max(map(int, re.findall(r"\?(\d+)", sql)), default=0)
            self.db.execute("EXPLAIN " + sql, [None] * n)
        self.db.execute(requete("UPDATE profil_transactions SET hors_profil"), ("t",))
        self.db.rollback()
        self.assertEqual(self.actives(), 1)


if __name__ == "__main__":
    unittest.main()
