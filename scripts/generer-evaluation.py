"""Reproduction locale du volet membres de donnees-enrichies.sql (horodatage ISO)."""
from pathlib import Path
import csv, datetime as dt, hashlib, json, math
base = Path(__file__).resolve().parents[1]
sql = (base / 'central/donnees-enrichies.sql').read_text(encoding='utf8')
def tuples(extrait):
    for ligne in extrait.splitlines():
        if ligne.strip().startswith('('):
            yield next(csv.reader([ligne.strip().rstrip(';,')[1:-1]],quotechar="'",skipinitialspace=True))
def h(chaine):
    return int(hashlib.md5(chaine.encode()).hexdigest()[:7],16)/268435456
membres, ops = [], []
for valeurs in tuples(sql.split('insert into t_membres values')[1].split(';')[0]):
    n,nom,prenom,naissance,ville,profession,revenu,ppe,quantite,mi,ma,ouvert=valeurs
    compte='CPT-P'+n.zfill(3)
    membres.append(dict(compte=compte,nom=nom,prenoms=prenom,morale=False,ouverture=ouvert,ville=ville,profession=profession,revenu=int(revenu)))
    mois=dt.date.fromisoformat(ouvert).replace(day=1)
    while mois<=dt.date(2026,11,1):
        for k in range(1,int(quantite)+1):
            cle=f'p{n}{mois} 00:00:00+00{k}'
            jour=mois+dt.timedelta(days=int(h(cle+'j')*27))
            if jour.weekday()==6: jour+=dt.timedelta(days=1)
            if str(jour)<ouvert: continue
            heure=dt.datetime.combine(jour,dt.time(8,20))+dt.timedelta(minutes=int(h(cle+'h')*440))
            montant=math.floor((int(mi)+h(cle+'m')*(int(ma)-int(mi)))/500+0.5)*500
            ops.append(dict(reference=f'VIG-P{n.zfill(3)}-{mois:%Y%m}-{k}',compte=compte,horodatage=heure.isoformat(),
                type='depot' if k%3 else 'retrait',sens='credit' if k%3 else 'debit',montant=montant,canal='guichet',ville=ville))
        mois=(mois+dt.timedelta(days=32)).replace(day=1)
for ligne in tuples(sql.split('-- Cas à détecter.')[1].split('insert into public.transactions')[0]):
    compte,ref,jour,heure,sens,montant,_,_,tiers,nature,canal,ville,pays=ligne
    ops.append(dict(reference=ref,compte=compte,horodatage=jour+'T'+heure+':00',sens=sens,montant=int(montant),
        type=nature,canal=canal,ville=ville,contrepartie=None if tiers=='null' else tiers,pays=None if pays=='null' else pays))
assert len(membres)==15 and len(set(o['reference'] for o in ops))==len(ops)
assert len([o for o in ops if o['reference'].startswith('VIG-CAS-10')])==22
(base/'desktop/src-tauri/assets/evaluation.json').write_text(json.dumps(dict(clients=membres,operations=ops),ensure_ascii=False,separators=(',',':')),encoding='utf8')
print(len(ops),'opérations fictives')
