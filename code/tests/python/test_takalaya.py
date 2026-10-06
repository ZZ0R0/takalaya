"""T10.1–T10.3 : le contrat, depuis Python (sans maturin : le .so renommé suffit).
D56 : Cortex RÉSOUT les chaînes (intern, role, vocabulary_id, candidates), puis écrit et lit PAR IDS."""
import sys, os, tempfile
sys.path.insert(0, os.path.dirname(__file__))
import takalaya as tk

def t10_01():
    m = tk.Takalaya("fr")
    math, science, assoc = m.intern("math"), m.intern("science"), m.vocabulary_id("assoc")
    m.accumulate(math, assoc, science, 2); m.accumulate(math, assoc, science, 3)
    assert m.weight(math, assoc, science) == 5
    assert m.links_all(math) == [(science, 5)] and m.name(science) == "science"

def t10_02():
    m = tk.Takalaya("fr")
    try: m.intern(""); raise AssertionError("aucune exception")
    except tk.TakalayaError as e: assert "vide" in str(e)
    x, assoc = m.intern("x"), m.vocabulary_id("assoc")
    try: m.accumulate(x, assoc, x, 1); raise AssertionError("aucune exception")
    except tk.TakalayaError as e: assert "réflexif" in str(e)

def t10_03():
    m = tk.Takalaya("fr")
    math, physique, science, calcul = (m.intern(w) for w in ("math", "physique", "science", "calcul"))
    assoc = m.vocabulary_id("assoc")
    m.accumulate(math, assoc, science, 2); m.accumulate(math, assoc, calcul, 3); m.accumulate(physique, assoc, science, 4); m.accumulate(physique, assoc, calcul, 1)
    c = m.closests(math); assert c[0][0] == physique and abs(c[0][1] - (4/3 + 0.75)) < 1e-5
    assert m.notion_count() == 4 and m.global_links_count() == 4
    p = os.path.join(tempfile.gettempdir(), "takalaya_py.rkyv"); m.save(p); back = tk.Takalaya.load(p); os.remove(p)
    assert back.weight_all(math, calcul) == 3 and "math\n" in back.to_text()
    build, army, dam = m.intern("build"), m.intern("army"), m.intern("dam")
    agent, patient = m.role("agent"), m.role("patient")
    e = m.event(build, [(agent, army), (patient, dam)])
    assert m.render(e) == "build{agent: army, patient: dam}" and m.has_nature(build, m.vocabulary_id("verbe"))
    assert m.matching(build, [(patient, dam)], [], []) == [e]
    assert m.weight(army, agent, build) == 1
    assert m.candidates("fr", "army") == [(army, 1)]

for t in (t10_01, t10_02, t10_03): t(); print(t.__name__, "ok")
