"""T10.1–T10.3 : le contrat, depuis Python (sans maturin : le .so renommé suffit)."""
import sys, os, tempfile
sys.path.insert(0, os.path.dirname(__file__))
import takalaya as tk

def t10_01():
    m = tk.Takalaya("fr"); m.accumulate("math", "science", 2); m.accumulate("math", "science", 3)
    assert m.weight("math", "science") == 5
    assert m.links("math") == [("science", 5)]

def t10_02():
    m = tk.Takalaya("fr")
    try: m.accumulate("", "x", 1); raise AssertionError("aucune exception")
    except tk.TakalayaError as e: assert "vide" in str(e)
    try: m.accumulate("x", "x", 1); raise AssertionError("aucune exception")
    except tk.TakalayaError as e: assert "réflexif" in str(e)

def t10_03():
    m = tk.Takalaya("fr")
    m.accumulate("math", "science", 2); m.accumulate("math", "calcul", 3); m.accumulate("physique", "science", 4); m.accumulate("physique", "calcul", 1)
    c = m.closests("math"); assert c[0][0] == "physique" and abs(c[0][1] - (4/3 + 0.75)) < 1e-5
    assert m.notion_count() == 4 and m.global_links_count() == 4
    p = os.path.join(tempfile.gettempdir(), "takalaya_py.rkyv"); m.save(p); back = tk.Takalaya.load(p); os.remove(p)
    assert back.weight("math", "calcul") == 3 and "math\n" in back.to_text()
    e = m.event("build", [("agent", "army"), ("patient", "dam")])
    assert m.render(e) == "build{agent: army, patient: dam}" and m.has_nature("build", "verbe")
    assert m.matching("build", [("patient", "dam")], [], []) == [e]
    assert m.weight_role("army", "agent", "build") == 1

for t in (t10_01, t10_02, t10_03): t(); print(t.__name__, "ok")
