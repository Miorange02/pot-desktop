"""Build pico's read-only English mini dictionary from ECDICT ecdict.csv.
Source revision and selection criteria are documented alongside the generated data.
"""
import csv
import hashlib
from pathlib import Path
import re
import struct
import sys
import zlib

source = Path(sys.argv[1])
out = Path(__file__).resolve().parents[1] / "src-tauri/services/dictionary"
PAGE = 256


def rows():
    with source.open(encoding="utf-8-sig", newline="") as data:
        for r in csv.DictReader(data):
            word = r["word"].strip().lower()
            if not r["translation"] or not re.fullmatch(r"[a-z][a-z '.+-]{0,72}",word):
                continue
            rank = min(int(r["bnc"] or 0) or 999999, int(r["frq"] or 0) or 999999)
            yield word,rank,r


core = set()
base = set()
for word,rank,r in rows():
    if rank<=2000:
        core.add(word)
    if rank<=30000 or r["tag"] or r["oxford"] or r["collins"]:
        base.add(word)

# Include frequent phrasal verbs and collocations as well as some terms used when reading technical docs.
extra = set("""machine learning|artificial intelligence|deep learning|natural language processing|web page|operating system|data structure|open source|software development|user interface|source code|computer science|programming language|data science|binary search|object oriented|user name|hello world|good morning|good evening|good night|take off|look up|look forward to|figure out|give up|by the way|as soon as possible|in terms of|in order to|take care of|break down|play a role|real time|thank you|well-known|e-mail|email|internet|browser|debug|debugger|repository|compile|compiler|programmer|algorithm|architecture|configuration|concurrency|asynchronous|synchronous|recursion|deployment|keyboard|clipboard|input|output|interface|parameter|syntax|context|prefix|dataset|database|download|upload|offline|online|render|optimize|workflow|pipeline|efficient|vocabulary|linguistics|analyze|ecosystem|insight|dictionary|translation|translate|apple|banana|quantum|theorem|pronunciation""".split("|"))
entries = {}
aliases = {}
for word,rank,r in rows():
    tokens=word.split()
    if not (word in base or word in extra or (2<=len(tokens)<=4 and all(t in core for t in tokens))):
        continue
    if word in entries and r['word']!=word:
        continue
    forms={}
    lemma=''
    for pair in r["exchange"].split("/"):
        code,_,form=pair.partition(":")
        form=form.lower()
        if form==word or not re.fullmatch("[a-z][a-z'-]{0,50}",form):
            continue
        if code=="0" and form in base:
            lemma=form
        elif code in ('s','i','p','d','3','r','t'):
            forms.setdefault(form,[]).append(code)
            if form not in aliases or rank<aliases[form][0]:
                aliases[form]=(rank,word)
    changes="/".join("".join(tags)+":"+form for form,tags in forms.items())
    meaning=r['translation'].strip().replace('\\r','')
    ipa=r['phonetic'].strip().replace('ә','ə')
    entries[word]=[ipa,meaning,lemma,changes,r['tag']]

# Retain distinct phonetic transcriptions for irregular plurals and past forms.
for word,_,r in rows():
    if word in aliases and word not in entries and r["phonetic"]:
        entries[word]=[r['phonetic'].strip().replace('ә','ə'),'',aliases[word][1],'','']
for word,(_,lemma) in aliases.items():
    entries.setdefault(word,['','',lemma,'',''])

def clean(field):
    return re.sub('[\x00-\x1f]+',' ',field)
pages=[]
words=sorted(entries)
for i in range(0,len(words),PAGE):
    block=words[i:i+PAGE]
    raw="\n".join("\t".join(map(clean,[w,*entries[w]])).rstrip("\t") for w in block).encode()
    assert len(raw)<256*1024
    pages.append((block[0].encode(),zlib.compress(raw,9)))
with (out/'english.potdict').open('wb') as f:
    f.write(struct.pack("<I",len(pages)))
    for word,block in pages:
        f.write(struct.pack("<BI",len(word),len(block)))
        f.write(word)
    for _,block in pages:
        f.write(block)
print(len(words),'keys',sum(1 for v in entries.values() if v[1]),'definitions',sum(1 for w in words if ' ' in w),'phrases',len(pages),'pages',(out/'english.potdict').stat().st_size,'bytes')
print('input sha256',hashlib.sha256(source.read_bytes()).hexdigest())
