"""T10.1–T10.3 et T10.10 : le contrat, depuis Python (sans maturin : le .so renommé suffit).
D56 : Cortex RÉSOUT les chaînes (intern, role, vocabulary_id, candidates), puis écrit et lit PAR IDS.
D58 : Cortex choisit les numéros de famille de sa base à sa création, par leur nom.
D59 : le pont est codé après l'étape 5 ; les tests qui demandent une fonction d'une étape plus tard (7 : candidates ;
10 pas 2 : accumulate_in_family, weight_in_family, links_in_family) sont SAUTÉS tant que cette fonction n'est pas exposée,
et passent d'eux-mêmes quand elle arrive. T10.5 vérifie en plus les primitives du parcours (étape 5) à travers le pont.
D60 : `test_archive` lit une base sauvée sans la charger (`Archive`) et deux bases comme une seule (`Archives`, ids `base << 40 | id`).

Construire le module :  cargo build --release --features python && cp target/release/libtakalaya.so tests/python/takalaya.so
Lancer :                python3 tests/python/test_takalaya.py
D137–D141 : `test_lectures_archive_code` (1er novembre 2026) — les lectures de calque sur `Archives`, les formes, `search_words`,
`parts_ordered`, `in_calque_many`. D150–D154 : `test_lectures_calque` (2 novembre 2026) — `node_lines`, `same_name_edges`, `neighbors(within=,
incoming_limit=)`, `incoming_counts`, `form_place_values`.
"""
import sys, os, tempfile
sys.path.insert(0, os.path.dirname(__file__))
import takalaya as tk

FAMILIES = dict(structure=0, stats=1, nature=2, derived=3)

def t10_01():
    m = tk.Takalaya("fr", **FAMILIES)
    math, science, assoc = m.intern("math"), m.intern("science"), m.role("assoc")     # D84 : `assoc` n'est plus réservé
    m.accumulate(math, assoc, science, 2); m.accumulate(math, assoc, science, 3)
    assert m.weight(math, assoc, science) == 5
    assert m.links_all(math) == [(science, 5)] and m.name(science) == "science"

def t10_02():
    m = tk.Takalaya("fr", **FAMILIES)
    try: m.intern(""); raise AssertionError("aucune exception")
    except tk.TakalayaError as e: assert "vide" in str(e)
    x, assoc = m.intern("x"), m.role("assoc")
    try: m.accumulate(x, assoc, x, 1); raise AssertionError("aucune exception")
    except tk.TakalayaError as e: assert "réflexif" in str(e)
    try: m.number("abc"); raise AssertionError("aucune exception")
    except tk.TakalayaError as e: assert "numérique" in str(e)

def t10_03():
    m = tk.Takalaya("fr", **FAMILIES)
    math, physique, science, calcul = (m.intern(w) for w in ("math", "physique", "science", "calcul"))
    assoc = m.role("assoc")
    m.accumulate(math, assoc, science, 2); m.accumulate(math, assoc, calcul, 3); m.accumulate(physique, assoc, science, 4); m.accumulate(physique, assoc, calcul, 1)
    c = m.closests(math); assert c[0][0] == physique and abs(c[0][1] - (4/3 + 0.75)) < 1e-5
    assert m.notion_count() == 4 + 1 and m.global_links_count() == 4                 # + le rôle `assoc` (D84)
    p = os.path.join(tempfile.gettempdir(), "takalaya_py.rkyv"); m.save(p); back = tk.Takalaya.load(p); os.remove(p)
    assert back.weight_all(math, calcul) == 3 and "math\n" in back.to_text()
    build, army, dam = m.intern("build"), m.intern("army"), m.intern("dam")
    agent, patient = m.role("agent"), m.role("patient")
    e = m.event(build, [(agent, army), (patient, dam)])
    assert m.render(e) == "build{agent: army, patient: dam}" and m.has_nature(build, m.vocabulary_id("verbe"))
    assert m.matching(build, [(patient, dam)], [], []) == [e]
    assert m.weight(army, agent, build) == 1
    assert m.find(build, [(patient, dam), (agent, army)]) == e and m.head(e) == build and m.parts(e) == [(agent, army), (patient, dam)]
    assert m.compound_count(e) == 1 and m.is_compound(e) and not m.is_compound(army)
    if hasattr(m, "candidates"):                                   # étape 7
        assert m.candidates("fr", "army") == [(army, 1)]
    else:
        print("  (candidates : étape 7, sauté)")

def t10_04_scope():
    """Étape 4 à travers le pont : portée, quantités, traces, surface."""
    m = tk.Takalaya("fr", **FAMILIES)
    p = m.prose()                                                     # D84 : la prose est une donnée, créée au premier besoin
    assert p["polarité"] == m.vocabulary_id("polarité") and m.takes_closed_values(p["polarité"])
    non, possible, aucun = m.vocabulary_id("non"), m.vocabulary_id("possible"), m.vocabulary_id("aucun")
    polarite, modalite, quant = m.vocabulary_id("polarité"), m.vocabulary_id("modalité"), m.vocabulary_id("quant")
    dog, fly, agent = m.intern("dog"), m.intern("fly"), m.role("agent")
    dogs = m.group(dog, [(quant, aucun)])
    e = m.event(fly, [(agent, dogs), (modalite, possible), (polarite, non)])
    assert m.is_negated(e) and m.modality(e) == possible and m.quantifier(dogs) == aucun and m.tense(e) is None
    assert m.matching(fly, [(agent, dog)], [(polarite, non)], []) == []
    kg, weight, lynx = m.intern("kg"), m.role("weight"), m.intern("lynx")
    q20, q25 = m.quantity(kg, m.number("20")), m.quantity(kg, m.number("25"), None)
    assert q20 == m.quantity(kg, m.number("20")) and m.render(q20) == "kg{valeur: 20}" and m.numeric(m.number("20")) == 20.0
    m.accumulate(lynx, weight, q20, 3); m.accumulate(lynx, weight, q25, 1)
    assert m.mean_quantity(lynx, weight) == (21.25, kg) and len(m.quantities(lynx, weight)) == 2
    fr = m.lang("fr"); assert fr == 1
    for _ in range(3): m.add_trait(e, fr, 0, 1)
    assert m.traits(e, fr, 0) == {1: 3} and m.traits(e, fr, 1) is None
    m.mark_seen(e, 1000); m.mark_seen(e, 900); assert m.seen(e) == (900, 1000)
    assert m.weight_recent(e, 1000, 365) == 1.0
    m.add_provenance(e, m.intern("doc0.txt")); m.add_provenance(e, m.intern("doc0.txt")); assert len(m.provenance(e)) == 1
    m.set_surface(e, "en", "No dog can fly"); m.set_surface(e, "en", "Dogs cannot fly")
    assert m.surface(e, "en") == "No dog can fly" and m.surface(e, "de") is None

def t10_05_walk():
    """Étape 5 à travers le pont : step, trace, proximité, motifs, compare, plan, fill."""
    m = tk.Takalaya("fr", **FAMILIES)
    assoc = m.role("assoc")
    for s, o, w in [("lynx", "forest", 3), ("lynx", "prey", 2), ("lynx", "fur", 4), ("lynx", "claw", 2),
                    ("cat", "fur", 5), ("cat", "claw", 3), ("cat", "mouse", 4),
                    ("wolf", "forest", 4), ("wolf", "prey", 5), ("wolf", "pack", 3)]:
        m.accumulate(m.intern(s), assoc, m.intern(o), w)
    hunt, agent, patient = m.intern("hunt"), m.role("agent"), m.role("patient")
    lynx, cat, wolf, mouse, deer = (m.intern(w) for w in ("lynx", "cat", "wolf", "mouse", "deer"))
    for _ in range(6): m.event(hunt, [(agent, cat), (patient, mouse)])
    for _ in range(5): m.event(hunt, [(agent, wolf), (patient, deer)])
    f1 = m.step(tk.Frontier.start(lynx), "closest", 2, width=10, max_depth=3, threshold=0.0)
    assert [p[0] for p in f1.partials()] == [cat, wolf] and len(f1) == 2
    f2 = m.step(f1, "follow", agent, width=10, max_depth=3, threshold=0.0)
    (node, depth, score, motif), = f2.partials()
    assert node == hunt and depth == 2 and score > 0 and motif == [m.vocabulary_id("≈"), agent]
    assert m.trace(f2, hunt) == [lynx, cat, hunt] and m.trace_roles(f2, hunt) == [(lynx, m.vocabulary_id("≈"), cat), (cat, agent, hunt)]
    assert m.proximity(lynx, [m.intern("forest"), m.intern("fur")]) == 7.0
    try: m.step(f1, "teleport", None, width=1, max_depth=1, threshold=0.0); raise AssertionError("aucune exception")
    except ValueError: pass
    m.set_motif([m.vocabulary_id("≈"), agent], None, 0.8)
    (roles, head, confidence), = m.motifs(); assert roles == [m.vocabulary_id("≈"), agent] and head is None and abs(confidence - 0.8) < 1e-6   # f32
    m.set_motif([m.vocabulary_id("≈"), agent], None, 1.0); assert m.motifs() == []
    kg, weight, cheetah = m.intern("kg"), m.role("weight"), m.intern("cheetah")
    m.accumulate(lynx, weight, m.quantity(kg, m.number("20")), 1); m.accumulate(cheetah, weight, m.quantity(kg, m.number("50")), 1)
    assert m.compare(lynx, cheetah, weight, 3) == "less" and m.compare(cheetah, lynx, weight, 3) == "greater" and m.compare(cat, lynx, weight, 3) == "unknown"
    requires, mean_col, read_rows, sum_ = m.role("requires"), m.intern("mean_col"), m.intern("read_rows"), m.intern("sum")
    m.accumulate(mean_col, requires, read_rows, 5); m.accumulate(mean_col, requires, sum_, 4); m.accumulate(read_rows, requires, mean_col, 1)
    tree = m.plan(mean_col, [requires], 4)
    assert tree.node == mean_col and [c.node for c in tree.children] == [read_rows, sum_] and tree.children[0].children == []
    manger, chat, renard, souris, lapin = (m.intern(w) for w in ("manger", "chat", "renard", "souris", "lapin"))
    for _ in range(340): m.event(manger, [(agent, chat), (patient, souris)])
    for _ in range(80): m.event(manger, [(agent, renard), (patient, lapin)])
    m.link_derived(renard, m.vocabulary_id("≈"), chat, 0.9)
    (similar, confidence), = m.derived(renard, m.vocabulary_id("≈")); assert similar == chat and abs(confidence - 0.9) < 1e-6
    verdict, yes, no, paths = m.fill(manger, [(agent, renard), (patient, souris)], width=10, max_depth=3, threshold=0.0)
    assert verdict == "yes" and yes > 0 and no == 0 and paths[0][2] is True and paths[0][0][0] == (renard, m.vocabulary_id("≈"), chat)
    assert m.fill(manger, [(agent, lapin), (patient, deer)], width=10, max_depth=3, threshold=0.0)[0] == "unknown"

def t10_10():
    """Une famille LIBRE depuis Python ; une famille déclarée refusée ; la base dit ses familles."""
    m = tk.Takalaya("fr", structure=7, stats=5, nature=3, derived=1)
    assert m.families() == {"structure": 7, "stats": 5, "nature": 3, "derived": 1}
    if not hasattr(m, "accumulate_in_family"):                     # étape 10 pas 2
        print("  (familles libres : étape 10 pas 2, sauté)"); return
    report, army, cite = m.intern("rapport_2026"), m.intern("army"), m.role("cite")
    m.accumulate_in_family(report, 4, cite, army, 2)
    assert m.weight_in_family(report, 4, cite, army) == 2 and m.links_in_family(report, 4, cite) == [(army, 2)]
    assert m.weight(report, cite, army) is None
    try: m.accumulate_in_family(report, 5, cite, army, 1); raise AssertionError("aucune exception")
    except tk.TakalayaError as e: assert "famille déclarée" in str(e)

def test_archive():
    """D60 : une base sauvée se lit sans être chargée (`Archive`), et plusieurs archives se lisent comme une seule base (`Archives`)."""
    m = tk.Takalaya("fr", **FAMILIES)
    build, army, dam, doc = m.intern("build"), m.intern("army"), m.intern("dam"), m.intern("doc/a.txt")
    agent, patient = m.role("agent"), m.role("patient")
    e = m.event(build, [(agent, army), (patient, dam)]); m.event(build, [(agent, army), (patient, dam)])
    m.add_provenance(e, doc); m.accumulate(army, m.role("assoc"), dam, 4)
    kg, weight = m.intern("kg"), m.role("weight"); m.accumulate(army, weight, m.quantity(kg, m.number("20")), 1)
    m.sleep()
    p = os.path.join(tempfile.gettempdir(), "takalaya_py_archive.rkyv"); m.save(p)
    a = tk.Archive.open(p); tk.Archive.check(p)
    assert a.id("army") == army and a.id("inconnu") is None and a.name(army) == "army" and a.render(e) == m.render(e)
    assert a.vocabulary_id("agent") == agent and a.role("agent") == agent and a.role("verbe") is None     # lecture : rien n'est créé
    assert a.roles() == m.roles() and a.allocated() == m.allocated() and a.notion_count() == m.notion_count()
    assert a.links_typed(army) == m.links_typed(army) and a.links_all(army) == m.links_all(army) and a.links(army, agent) == m.links(army, agent)
    assert a.sources_all(build) == m.sources_all(build) and a.occurrences_all(army) == [e] and a.parts(e) == [(agent, army), (patient, dam)]
    assert a.part(e, agent) == army and a.head(e) == build and a.is_compound(e) and not a.is_compound(army) and a.compound_count(e) == 2
    assert a.provenance(e) == [doc] and a.numeric(m.number("20")) == 20.0 and a.weight(army, agent, build) == 2
    assert a.pmi(army, agent, build) == m.pmi(army, agent, build) and a.links_pmi(army) == m.links_pmi(army) and a.closests(army) == m.closests(army)
    assert a.has_nature(build, m.vocabulary_id("verbe")) and a.quantities(army, weight) == m.quantities(army, weight)
    assert a.matching(build, [(patient, dam)], [], []) == [e] and a.find(build, [(patient, dam), (agent, army)]) == e
    f = a.step(tk.Frontier.start(army), "follow", agent, width=10, max_depth=3, threshold=0.0)        # le parcours lit l'archive
    assert [n for n, *_ in f.partials()] == [build] and a.trace(f, build) == [army, build]
    assert not hasattr(a, "accumulate") and not hasattr(a, "save") and not hasattr(a, "intern")      # lecture seule
    # deux bases comme une seule : la seconde crée ses rôles dans un autre ordre
    n = tk.Takalaya("fr", **FAMILIES)
    pays, agent_n = n.role("pays"), n.role("agent")
    assert agent_n != agent
    paris, france, cat, eat = n.intern("paris"), n.intern("france"), n.intern("cat"), n.intern("eat")
    n.accumulate(paris, pays, france, 7); e_n = n.event(eat, [(agent_n, cat)]); n.intern("army")
    q = os.path.join(tempfile.gettempdir(), "takalaya_py_archive2.rkyv"); n.save(q)
    both = tk.Archives.open([p, q])
    g = lambda i: tk.Archives.compose(1, i)
    assert both.base_count() == 2 and tk.Archives.decompose(g(cat)) == (1, cat) and g(cat) == 1 << 40 | cat
    assert both.id("army") == army and both.ids("army") == [army, g(n.id("army"))] and both.twins(army) == [g(n.id("army"))]
    assert both.vocabulary_id("agent") == agent and both.role("pays") == g(pays)                     # le vocabulaire par le nom
    assert both.links_typed(g(cat)) == [(agent, g(eat), 1)] and both.part(g(e_n), agent) == g(cat) and both.parts(g(e_n)) == [(agent, g(cat))]
    assert both.links(g(paris), g(pays)) == [(g(france), 7)] and both.links(army, g(pays)) == [] and both.weight(g(cat), agent, g(eat)) == 1
    assert both.render(g(e_n)) == "eat{agent: cat}" and both.name(g(paris)) == "paris" and both.is_compound(g(e_n))
    assert sorted(both.name(r) for r in both.roles()).count("agent") == 1 and both.notion_count() == m.notion_count() + n.notion_count()
    # D95 : les k premiers et la limite rendent le début des listes entières, sur la base, l'archive et les archives réunies
    for node in (army, build, dam, agent):
        for k in (0, 1, 3, 100):
            assert m.closests(node, k) == m.closests(node)[:k] and a.closests(node, k) == a.closests(node)[:k]
            assert m.sources_all(node, k) == m.sources_all(node)[:k] and a.sources_all(node, limit=k) == a.sources_all(node)[:k]
            assert both.closests(node, k) == both.closests(node)[:k] and both.sources_all(node, k) == both.sources_all(node)[:k]
    os.remove(p); os.remove(q)

def test_calques():
    """Étape 11 (V3, D73) à travers le pont : un calque, son chemin, ses membres, la portée d'un nom, un schéma et son erreur, une
    version posée sur un fichier (remplacer, rendre, rembobiner, consolider), les comptes par sous-arbre, et l'archive."""
    m = tk.Takalaya("en", **FAMILIES)
    projet, fichier, fonction_t, variable = (m.intern(w) for w in ("projet", "python_fichier", "python_fonction", "variable"))
    poc = m.create_calque(None, projet, "poc")
    dates = m.create_calque(poc, fichier, "ingestion/dates.py")
    est_date = m.create_calque(dates, fonction_t, "est_date")
    assert m.calque_path(est_date) == [est_date, dates, poc] and m.calque_parent(est_date) == dates
    assert m.calque_members(dates, fonction_t) == [est_date] and m.calque_type(est_date) == fonction_t
    forme = m.intern_in_calque(dates, "FORME_DATE", variable)
    assert m.resolve_name("FORME_DATE", est_date) == forme and m.resolve_name("FORME_DATE", poc) is None and m.id("FORME_DATE") is None
    # le rang : f(a, b) ≠ f(b, a)
    appel, f, a, b, argument = m.intern("appel"), m.intern("f"), m.intern("a"), m.intern("b"), m.role("argument")
    a1, a2 = m.ranked_role(argument, 1), m.ranked_role(argument, 2)
    c1, _ = m.compound(appel, [(a1, a), (a2, b)], 1); c2, _ = m.compound(appel, [(a1, b), (a2, a)], 1)
    assert c1 != c2 and sorted(m.matching(appel, [(argument, a)], [], [])) == [c1, c2] and m.matching(appel, [(a1, a)], [], []) == [c1]
    # un schéma et son refus, levé comme TakalayaError avec le message de la règle
    python = m.declare_schema("schéma:python")
    typed = m.declare_type(python, "python_fonction")
    parametre = m.declare_role(python, "paramètre")
    parametre_t = m.declare_type(python, "paramètre")                    # D76 : un type et un rôle de même nom, deux nœuds
    assert parametre_t != parametre and m.schema_role(python, "paramètre") == parametre and m.schema_type(python, "paramètre") == parametre_t
    assert m.resolve_name_as("vocabulaire", "paramètre", python, m.vocabulary_id("type")) == parametre_t
    try: m.resolve_name_in("vocabulaire", "paramètre", python); raise AssertionError("aucune exception")
    except tk.TakalayaError as error: assert "plusieurs nœuds" in str(error), error
    prose = m.prose_schema(); article_t = m.declare_type(prose, "prose_article")
    corpus = m.create_calque(None, m.intern("corpus"), "wikipedia")
    article = m.create_calque(corpus, article_t, "John Stafford")
    fn = m.create_calque(dates, typed, "typée")
    x = m.intern_in_calque(fn, "x")
    m.compound_in(fn, typed, [(parametre, x)], 1)
    try: m.compound_in(article, typed, [(parametre, x)], 1); raise AssertionError("aucune exception")
    except tk.TakalayaError as error: assert "refusé dans le calque" in str(error), error
    # une version posée sur dates.py : remplacer le motif, rendre, rembobiner, consolider
    text = 'FORME_DATE = r"d:\\d{4}-\\d{2}-\\d{2}"\ndef est_date(base):\n    return FORME_DATE.match(base)\n'
    m.set_source(dates, text)
    literal_text = 'r"d:\\d{4}-\\d{2}-\\d{2}"'
    start = text.index(literal_text)
    literal = m.intern(literal_text); m.set_span(literal, dates, start, start + len(literal_text))
    new_literal = m.intern('r"d:\\d{4}"')
    v = m.open_version(dates)
    m.version_replace(v, literal, new_literal)
    expected = text.replace(literal_text, 'r"d:\\d{4}"')
    assert m.render_source(dates, v) == expected and m.render_source(dates) == text
    m.rewind_version(v); assert m.render_source(dates, v) == text
    try: m.version_compound_in(v, article, appel, [(argument, a)], 1); raise AssertionError("aucune exception")
    except tk.TakalayaError as error: assert "hors du sous-arbre" in str(error), error
    m.version_replace(v, literal, new_literal); m.commit_version(v); m.fold_into(v)
    assert m.source(dates) == expected and m.span(new_literal) == (dates, start, start + len('r"d:\\d{4}"'))
    # les comptes par sous-arbre
    chat, courir, agent = m.intern("chat"), m.intern("courir"), m.role("agent")
    m.adopt_in_schema(prose, agent)
    other = m.create_calque(corpus, article_t, "Jane Doe")
    m.event_in(article, courir, [(agent, chat)]); m.event_in(other, courir, [(agent, chat)])
    assert m.subtree_weight(corpus, chat, agent, courir) == 2 and m.subtree_weight(article, chat, agent, courir) == 1
    assert m.compute_subtree_counts() >= 1
    # l'archive lit les mêmes calques
    p = os.path.join(tempfile.gettempdir(), "takalaya_py_calques.rkyv"); m.save(p)
    arch = tk.Archive.open(p)
    assert arch.calque_path(est_date) == [est_date, dates, poc] and arch.resolve_name("FORME_DATE", est_date) == forme
    assert arch.render_source(dates) == expected and arch.subtree_weight(corpus, chat, agent, courir) == 2 and arch.calque_schema(fn) == python
    os.remove(p)

def test_occurrences_et_portee():
    """D74, D75 à travers le pont : deux lectures de `n` dans `est_annee` sont deux occurrences, chacune son étendue ; le renommage par
    une version avec le texte des occurrences neuves ; la classe sautée depuis sa méthode, les natifs après le fichier."""
    m = tk.Takalaya("en", **FAMILIES)
    texte = "def est_annee(texte: str) -> bool:\n    n = _entier(texte)\n    return n is not None and 1000 <= n <= 2100\n"
    poc = m.create_calque(None, m.intern("projet"), "poc")
    dates = m.create_calque(poc, m.intern("fichier"), "dates.py"); m.set_source(dates, texte)
    est_annee = m.create_calque(dates, m.intern("fonction"), "est_annee")
    nom, n, lecture, nombre = m.intern("nom"), m.intern("n"), m.intern("lecture"), m.intern("nombre")
    nom_du_nom, contexte = m.role("attribut:nom"), m.role("attribut:contexte")
    debuts = [texte.index("n is"), texte.index("<= n <=") + 3]
    n1, n2 = (m.occurrence_in(est_annee, nom, [(nom_du_nom, n), (contexte, lecture)], dates, d, d + 1) for d in debuts)
    assert n1 != n2 and m.span(n1) == (dates, debuts[0], debuts[0] + 1) and m.subtree_weight(est_annee, lecture, contexte, nom) == 2
    # D78 : la comparaison `1000 <= n <= 2100` contient n2 ; renommer n2 la reconstruit
    compare1, debut_cmp = m.ranked_role(m.role("comparé"), 1), texte.index("1000 <=")
    cmp = m.occurrence_in(est_annee, m.intern("comparaison"), [(compare1, n2)], dates, debut_cmp, debut_cmp + len("1000 <= n <= 2100"))
    v = m.open_version(dates)
    neufs = []
    for ancien in (n1, n2):
        neuf, _ = m.version_compound_in(v, est_annee, nom, [(nom_du_nom, nombre), (contexte, lecture), (m.vocabulary_id("octet"), m.part(ancien, m.vocabulary_id("octet")))], 1)
        m.version_set_text(v, neuf, "nombre"); m.version_replace(v, ancien, neuf); neufs.append(neuf)
    attendu = texte.replace("return n is", "return nombre is").replace("<= n <=", "<= nombre <=")
    assert m.render_source(dates, v) == attendu and m.render_source(dates) == texte
    m.fold_into(v); assert m.source(dates) == attendu
    [neuf_cmp] = [c for c, _ in m.callers(neufs[1], compare1)]
    assert neuf_cmp != cmp and m.compound_count(cmp) == 0 and m.span(cmp) is None
    assert attendu[m.span(neuf_cmp)[1]:m.span(neuf_cmp)[2]] == "1000 <= nombre <= 2100"
    # la portée réglée par le schéma
    python = m.declare_schema("schéma:python")
    fichier_t, classe_t, fonction_t, natifs_t = (m.declare_type(python, w) for w in ("fichier", "classe", "fonction", "natifs"))
    natifs = m.create_calque(python, natifs_t, "python:natifs")
    f = m.create_calque(poc, fichier_t, "m.py"); c = m.create_calque(f, classe_t, "C"); meth = m.create_calque(c, fonction_t, "methode")
    a_f, a_c, len_n = m.intern_in_calque(f, "a"), m.intern_in_calque(c, "a"), m.intern_in_calque(natifs, "len")
    assert m.resolve_name("a", meth) == a_c and m.resolve_name("len", meth) is None
    m.add_rule(classe_t, m.vocabulary_id("invisible_depuis"), fonction_t); m.add_rule(fichier_t, m.vocabulary_id("puis"), natifs)
    assert m.resolve_name("a", meth) == a_f and m.resolve_name("a", c) == a_c and m.resolve_name("len", meth) == len_n

def test_regles_recette():
    """D79 à D85 à travers le pont : `schéma:recette`, un schéma que le code ne connaît pas, écrit par l'API seule ; chaque règle est un
    nœud (lue, comptée, retirée, modifiée dans une version) ; takalaya fait respecter chacune (les refus levés comme TakalayaError) ;
    sa négation par un office ; l'archive lit les mêmes règles."""
    m = tk.Takalaya("fr", **FAMILIES)
    v = m.vocabulary_id
    CONTIENT, ACCEPTE, PARMI, VERS, OFFICE, NEGATION = v("contient"), v("accepte"), v("parmi"), v("vers"), v("office"), v("office:négation")
    assert (CONTIENT, ACCEPTE, OFFICE, NEGATION) == (24, 25, 32, 33) and v("polarité") is None      # D84 : 38 réservés, pas de prose
    s = m.declare_schema("schéma:recette")
    recette, etape, ingredient = m.declare_type(s, "recette"), m.declare_type(s, "étape"), m.declare_type(s, "ingrédient")
    action, utilise, temps, statut = (m.declare_role(s, n) for n in ("action", "ingrédient_utilisé", "temps_de_cuisson", "statut"))
    cuisson = m.declare_role(etape, "cuisson")                                   # un rôle propre aux étapes
    four, poele, casserole = (m.declare_value(cuisson, n) for n in ("four", "poêle", "casserole"))
    annulee = m.declare_value(statut, "annulée")
    contient_etape = m.add_rule(etape, CONTIENT, etape)                         # une étape contient des étapes : un nœud, pas une arête réflexive
    assert m.add_rule(etape, CONTIENT, etape) == contient_etape                 # la même règle : le même nœud
    m.add_rule(recette, CONTIENT, etape, au_moins=1); m.add_rule(recette, CONTIENT, ingredient, au_plus=2)
    trois = m.add_rule(recette, ACCEPTE, temps, au_plus=3)
    m.add_rule(etape, ACCEPTE, action, au_moins=1)
    for r in (cuisson, utilise, statut): m.add_rule(etape, ACCEPTE, r)
    m.add_rule(utilise, VERS, ingredient); m.add_rule(cuisson, PARMI, four); m.add_rule(cuisson, PARMI, poele); m.add_rule(statut, PARMI, annulee)
    m.declare_office(statut, NEGATION, annulee)
    assert m.rule(trois) == {"id": trois, "calque": recette, "sorte": ACCEPTE, "cible": temps, "au_moins": None, "au_plus": 3, "pour": None, "compte": 1}
    assert len(m.rules_of(etape)) == 5 and m.offices(NEGATION) == [(m.rules_of(statut)[-1], statut, annulee)]
    crepes = m.create_calque(None, recette, "crêpes")
    preparer = m.create_calque(crepes, etape, "préparer"); m.create_calque(preparer, etape, "mélanger")
    farine = m.intern_in_calque(crepes, "farine", ingredient); m.intern_in_calque(crepes, "lait", ingredient)
    assert m.missing_members(crepes) == [] and m.missing_members(m.create_calque(None, recette, "vide")) == [(etape, 1, 0)]
    melanger, cuire = m.intern("mélanger"), m.intern("cuire")
    m.compound_in(preparer, etape, [(action, melanger), (utilise, farine), (cuisson, four)], 1)
    for parts, message in [([(utilise, farine)], "fois au moins"), ([(action, melanger), (cuisson, casserole)], "n'est pas permise"),
                           ([(action, melanger), (utilise, melanger)], "type attendu")]:
        try: m.compound_in(preparer, etape, parts, 1); raise AssertionError("aucune exception")
        except tk.TakalayaError as error: assert message in str(error), error
    try: m.intern_in_calque(crepes, "oeufs", ingredient); raise AssertionError("aucune exception")
    except tk.TakalayaError as error: assert "contient déjà 2" in str(error), error
    try: m.create_calque(preparer, recette, "intrus"); raise AssertionError("aucune exception")
    except tk.TakalayaError as error: assert "ne contient pas" in str(error), error
    minutes = [m.number(x) for x in ("5", "10", "15", "20")]
    try: m.compound_in(crepes, recette, [(temps, x) for x in minutes], 1); raise AssertionError("aucune exception")
    except tk.TakalayaError as error: assert "3 fois au plus" in str(error), error
    annulee_e, _ = m.compound_in(preparer, etape, [(action, cuire), (statut, annulee)], 1)
    assert m.is_negated(annulee_e)
    # dans une version : 4 temps de cuisson ; la base reste à 3 ; rewind puis fold_into
    w = m.open_version(None)
    quatre = m.version_modify_rule(w, trois, au_plus=4)
    m.version_compound_in(w, crepes, recette, [(temps, x) for x in minutes], 1)
    assert quatre in m.version_rules_of(w, recette) and trois in m.rules_of(recette)
    m.rewind_version(w); assert trois in m.version_rules_of(w, recette)
    quatre = m.version_modify_rule(w, trois, au_plus=4); m.fold_into(w)
    assert m.rules_of(recette).count(quatre) == 1 and m.rule(trois)["compte"] == 0
    m.compound_in(crepes, recette, [(temps, x) for x in minutes], 1)
    m.retire_rule(contient_etape)                                               # plus aucune règle `contient` pour étape : tout y passe
    m.create_calque(preparer, recette, "une recette dans une étape")
    assert contient_etape not in m.rules_of(etape) and m.rule(contient_etape)["compte"] == 0
    # l'archive lit les règles
    p = os.path.join(tempfile.gettempdir(), "takalaya_py_regles.rkyv"); m.save(p)
    a = tk.Archive.open(p)
    assert a.rules_of(recette) == m.rules_of(recette) and a.rule(quatre) == m.rule(quatre) and a.offices(NEGATION) == m.offices(NEGATION)
    os.remove(p)

def test_rendu():
    """D87 à D91 à travers le pont : une recette écrite par les gabarits de `schéma:recette` (aucune ligne de Rust ne la connaît) ; une
    version ajoute une étape à un texte existant : seul ce qu'il faut change, `rewind_version` rend le texte, `fold_into` donne à
    l'étape neuve l'étendue de son texte."""
    m = tk.Takalaya("fr", **FAMILIES)
    RENDU = m.vocabulary_id("rendu")
    assert RENDU == 39
    s = m.declare_schema("schéma:recette")
    recette, etape = m.declare_type(s, "recette"), m.declare_type(s, "étape")
    titre, texte, contenu = m.declare_role(s, "attribut:titre"), m.declare_role(s, "attribut:texte"), m.declare_role(s, "étape")
    m.add_rule(recette, RENDU, pour=m.intern("# {attribut:titre}{étape/}"))
    m.add_rule(etape, RENDU, pour=m.intern("\\n- {attribut:texte}"))
    source = "# Crêpes\n- mélanger\n- cuire\n"
    fichier = m.create_calque(None, recette, "crepes.md")
    m.set_source(fichier, source); m.set_span(fichier, fichier, 0, len(source.encode()))
    m.accumulate(fichier, titre, m.intern("Crêpes"), 1)
    def ligne(calque, mot):
        debut = source.encode().index(mot.encode())
        return m.occurrence_in(calque, etape, [(texte, m.intern(mot))], fichier, debut, debut + len(mot.encode()))
    melanger, cuire = ligne(fichier, "mélanger"), ligne(fichier, "cuire")
    # les spans des étapes couvrent « - mot »
    for n in (melanger, cuire):
        _, d, f = m.span(n); m.set_span(n, fichier, d - 2, f)
    un, deux, trois = (m.ranked_role(contenu, k) for k in (1, 2, 3))
    m.accumulate(fichier, un, melanger, 1); m.accumulate(fichier, deux, cuire, 1)
    assert m.render_rules(fichier) == "# Crêpes\n- mélanger\n- cuire"
    v = m.open_version(fichier)
    reposer = m.version_occurrence_in(v, fichier, etape, [(texte, m.intern("laisser reposer"))])
    assert m.render_rules(reposer, v) == "- laisser reposer"
    m.version_set(v, fichier, deux, cuire, 0); m.version_accumulate(v, fichier, deux, reposer, 1); m.version_accumulate(v, fichier, trois, cuire, 1)
    attendu = "# Crêpes\n- mélanger\n- laisser reposer\n- cuire\n"
    assert m.render_source(fichier, v) == attendu and m.render_source(fichier) == source
    m.commit_version(v); m.rewind_version(v); assert m.render_source(fichier, v) == attendu
    w = m.open_version(fichier); m.version_set(w, fichier, un, melanger, 0); m.rewind_version(w); assert m.render_source(fichier, w) == source
    m.fold_into(v)
    _, d, f = m.span(reposer)
    assert m.source(fichier) == attendu and attendu.encode()[d:f].decode() == "- laisser reposer"

def test_ecritures_par_lots():
    # D101 : event_batch et accumulate_batch écrivent la même base que les appels un à un (octet pour octet), et rendent les refus
    def remplir(par_lots):
        m = tk.Takalaya("fr", **FAMILIES)
        agent, patient, assoc = m.role("agent"), m.role("patient"), m.role("assoc")
        build, army, dam, cat = m.intern("build"), m.intern("army"), m.intern("dam"), m.intern("cat")
        doc = m.intern_in("doc", "d1")
        evenements = [(build, [(agent, army), (patient, dam)], doc), (build, [(agent, army), (patient, dam)], None), (build, [(agent, 999_999)], doc), (build, [(agent, cat)], doc)]
        liens = [(army, assoc, dam, 2), (cat, assoc, cat, 1), (dam, assoc, army, 1)]
        if par_lots:
            rendus, refus = m.event_batch(evenements), m.accumulate_batch(liens)
        else:
            rendus, refus = [], []
            for verbe, parties, d in evenements:
                avant = m.allocated()
                try:
                    e = m.event(verbe, parties)
                except Exception as erreur:
                    rendus.append((None, False, str(erreur))); continue
                if d is not None: m.add_provenance(e, d)
                rendus.append((e, m.allocated() != avant, None))
            for lien in liens:
                try: m.accumulate(*lien); refus.append(None)
                except Exception as erreur: refus.append(str(erreur))
        p = os.path.join(tempfile.gettempdir(), f"takalaya_py_lots_{par_lots}.rkyv"); m.save(p)
        octets = open(p, "rb").read(); os.remove(p)
        return rendus, refus, octets
    un_a_un, lots = remplir(False), remplir(True)
    assert un_a_un == lots, (un_a_un[:2], lots[:2])
    rendus, refus, _ = lots
    assert rendus[0][1] and not rendus[1][1] and rendus[0][0] == rendus[1][0] and rendus[2][0] is None and rendus[2][2] and rendus[3][1]
    assert refus[0] is None and refus[1] and refus[2] is None

def test_ecriture_par_lots_nommes():
    # D129 : write_batch, mots et rôles donnés par leur nom, écrit la même base que les appels un à un (octet pour octet) ; une date
    # gardée dans le cache de la session n'appelle quantity qu'une fois ; les refus sont rendus à leur place, le lot continue
    def remplir(nomme):
        m = tk.Takalaya("en", **FAMILIES)
        m.prose()
        date, polarite, non = m.intern("date"), m.vocabulary_id("polarité"), m.vocabulary_id("non")
        if nomme:
            q = ("cache", "d:1936", ("quantity", date, ("number", "1936")))
            ids, refus, neufs = m.write_batch([
                ("resolve", ("in", "doc", "Fame")),
                ("accumulate", "fame", "alias", "fame (1936 film)", 1),
                ("event", "direct", [("agent", "charles brabin"), ("moment", q), (polarite, non)], ("ref", 0)),
                ("event", "direct", [("agent", "charles brabin"), ("moment", q), (polarite, non)], ("in", "doc", "Fame")),
                ("accumulate", "fame", "alias", "fame", 1),
                ("accumulate", "fame (1936 film)", ("role", "naissance"), q, 1),
            ])
            rendus = (ids[0], ids[2], ids[3], neufs, [i for i, _ in refus])
        else:
            doc = m.intern_in("doc", "Fame")
            fame, alias, film = m.intern("fame"), m.role("alias"), m.intern("fame (1936 film)")
            m.accumulate(fame, alias, film, 1)
            agent, brabin, moment = m.role("agent"), m.intern("charles brabin"), m.role("moment")
            q = m.quantity(date, m.number("1936"), None)
            direct = m.intern("direct")
            e1 = m.event(direct, [(agent, brabin), (moment, q), (polarite, non)]); m.add_provenance(e1, doc)
            e2 = m.event(direct, [(agent, brabin), (moment, q), (polarite, non)]); m.add_provenance(e2, doc)
            try: m.accumulate(fame, alias, fame, 1)
            except Exception: pass
            m.accumulate(film, m.role("naissance"), q, 1)
            rendus = (doc, e1, e2, 1, [4])
        p = os.path.join(tempfile.gettempdir(), f"takalaya_py_nomme_{nomme}.rkyv"); m.save(p)
        octets = open(p, "rb").read(); os.remove(p)
        return rendus, octets
    assert remplir(False) == remplir(True)
    m = tk.Takalaya("en", **FAMILIES)
    for mauvais in ([("ecrire", "a")], [("accumulate", "a", "b")], [("resolve", ("quantite", 1, 2))]):
        try: m.write_batch(mauvais); raise AssertionError(mauvais)
        except ValueError: pass
    assert m.allocated() == tk.Takalaya("en", **FAMILIES).allocated()   # une forme fausse : rien n'est écrit

def test_gil_relache():
    # D99 : pendant save et load, le GIL est relâché : un autre fil Python avance d'au moins 35 % de ce qu'il ferait libre.
    # Mesuré le 28 octobre : avant D99, 4 à 19 % (il ne tourne que dans les tranches de 5 ms autour de l'appel) ; après, 72 à 104 %.
    import threading, time
    m = tk.Takalaya("fr", **FAMILIES)
    assoc = m.role("assoc")
    ids = [m.intern(f"n{i}") for i in range(20_000)]
    for i in range(20_000):
        for j in (1, 7, 31, 101, 977, 4001, 9973, 15013):
            m.accumulate(ids[i], assoc, ids[(i + j) % 20_000], 1)
    p = os.path.join(tempfile.gettempdir(), "takalaya_py_gil.rkyv")
    compteur, arret = [0], threading.Event()
    def compter():
        while not arret.is_set(): compteur[0] += 1
    fil = threading.Thread(target=compter); fil.start()
    time.sleep(0.05)
    debut, avant = time.perf_counter(), compteur[0]; time.sleep(0.1)
    rythme = (compteur[0] - avant) / (time.perf_counter() - debut)
    parts = []
    for appel in (lambda: m.save(p), lambda: tk.Takalaya.load(p)):
        avant, debut = compteur[0], time.perf_counter(); appel()
        parts.append((compteur[0] - avant) / (rythme * (time.perf_counter() - debut)))
    arret.set(); fil.join(); os.remove(p)
    assert all(part > 0.35 for part in parts), parts

def test_reflexion():
    """D109 à D115 à travers le pont (les noms qu'emploie l'environnement de réflexion de Cortex) : une recette modifiée dans une
    version ; ce que la version a écrit se lit comme la base (liens, tête, type, chemin, nom), le parent de structure, le retour à une
    étape gardée."""
    m = tk.Takalaya("fr", **FAMILIES)
    RENDU = m.vocabulary_id("rendu")
    s = m.declare_schema("schéma:recette")
    recette, section, etape = m.declare_type(s, "recette"), m.declare_type(s, "section"), m.declare_type(s, "étape")
    texte, contenu = m.declare_role(s, "attribut:texte"), m.declare_role(s, "étape")
    m.add_rule(recette, RENDU, pour=m.intern("{étape/}"))
    m.add_rule(etape, RENDU, pour=m.intern("\\n- {attribut:texte}"))
    source = "- mélanger\n- cuire\n"
    fichier = m.create_calque(None, recette, "crepes.md")
    m.set_source(fichier, source); m.set_span(fichier, fichier, 0, len(source.encode()))
    def ligne(mot):
        debut = source.encode().index(mot.encode()) - 2
        return m.occurrence_in(fichier, etape, [(texte, m.intern(mot))], fichier, debut, debut + 2 + len(mot.encode()))
    melanger, cuire = ligne("mélanger"), ligne("cuire")
    un, deux, trois = (m.ranked_role(contenu, k) for k in (1, 2, 3))
    m.accumulate(fichier, un, melanger, 1); m.accumulate(fichier, deux, cuire, 1)
    # D110 : le parent de structure (un lien compté du calque où l'étape est rangée) ; un mot n'en a pas
    assert m.structure_parent(cuire) == (fichier, deux) and m.structure_parent(m.intern("cuire")) is None
    v = m.open_version(fichier)
    assert m.version_step_count(v) == 0
    reposer = m.version_occurrence_in(v, fichier, etape, [(texte, m.intern("laisser reposer"))])
    m.version_set(v, fichier, deux, cuire, 0); m.version_accumulate(v, fichier, deux, reposer, 1); m.version_accumulate(v, fichier, trois, cuire, 1)
    m.commit_version(v)
    # D109 : les lectures à travers la version
    assert (deux, reposer, 1) in m.version_links_typed(v, fichier) and (deux, cuire, 1) not in m.version_links_typed(v, fichier)
    assert (deux, cuire, 1) in m.links_typed(fichier)
    assert m.version_head(v, reposer) == etape and m.head(reposer) is None and m.version_is_compound(v, reposer)
    assert m.version_calque_type(v, reposer) == etape and m.version_calque_path(v, reposer) == [reposer, fichier]
    assert m.version_calque_parent(v, reposer) == fichier and m.version_exists(v, reposer)
    assert m.structure_parent(reposer, v) == (fichier, deux) and m.structure_parent(cuire, v) == (fichier, trois)
    assert m.version_links_in_family(v, fichier, FAMILIES["stats"], deux) == [(reposer, 1)]
    assert m.version_sources_in_family(v, reposer, FAMILIES["stats"], deux) == [fichier]
    servir = m.version_create_calque(v, fichier, section, "servir")
    assert m.version_name(v, servir) == "servir" and m.name(servir) is None and m.version_is_calque(v, servir)
    m.commit_version(v)
    # D111 : revenir à l'étape 1
    assert m.version_step_count(v) == 2
    m.rewind_to(v, 1)
    assert m.version_step_count(v) == 1 and m.version_name(v, servir) is None
    assert m.render_source(fichier, v) == "- mélanger\n- laisser reposer\n- cuire\n"
    try: m.rewind_to(v, 2); raise AssertionError("aucune exception")
    except tk.TakalayaError as e: assert "étape" in str(e)
    m.rewind_to(v, 0); assert m.render_source(fichier, v) == source
    # D114 : un lien d'un rôle de structure que le type n'accepte pas est refusé dans une version (`recette` accepte `étape`, ordonné)
    m.add_rule(recette, m.vocabulary_id("ordonné"), contenu)
    servir_chaud = m.version_occurrence_in(v, fichier, etape, [(texte, m.intern("servir chaud"))])
    try: m.version_accumulate(v, fichier, contenu, servir_chaud, 1); raise AssertionError("aucune exception")
    except tk.TakalayaError as e: assert "rang" in str(e)
    m.version_accumulate(v, fichier, trois, servir_chaud, 1)
    # D115 : un fait d'un autre schéma dans un calque, par l'import
    x = m.declare_schema("schéma:exécution")
    resultat, verdict = m.declare_type(x, "résultat_de_test"), m.declare_role(x, "verdict")
    try: m.compound_in(fichier, resultat, [(verdict, m.intern("ok"))], 1); raise AssertionError("aucune exception")
    except tk.TakalayaError as e: assert "refusé" in str(e)
    m.import_schema(s, x)
    m.compound_in(fichier, resultat, [(verdict, m.intern("ok"))], 1)
    m.drop_version(v)
    # D112 : une version à ids propres ; la même écriture, jouée deux fois (la version jetée entre les deux), rend les mêmes ids ; le
    # numéro d'une version jetée est redonné ; fold_into_ids renumérote dans la base
    def jouer():
        w = m.open_version(fichier, own_ids=True)
        n = m.version_occurrence_in(w, fichier, etape, [(texte, m.intern("goûter"))])
        m.version_set(w, fichier, deux, cuire, 0); m.version_accumulate(w, fichier, deux, n, 1); m.version_accumulate(w, fichier, trois, cuire, 1)
        return w, n, m.render_source(fichier, w)
    w, n, rendu = jouer(); m.drop_version(w)
    assert (w, n, rendu) == jouer() and n >= 2**31 and m.version_has_own_ids(w)
    fusions, table = m.fold_into_ids(w)
    neuf = dict(table)[n]
    assert fusions == 0 and neuf < 2**31 and m.source(fichier) == rendu == "- mélanger\n- goûter\n- cuire\n"
    _, d, f = m.span(neuf); assert rendu.encode()[d:f].decode() == "- goûter"
    # D116 : les sorties d'un nœud, en un appel (base, version, archive)
    p = tk.Takalaya("fr", **FAMILIES)
    agent, patient, assoc = p.role("agent"), p.role("patient"), p.role("assoc")
    build, destroy, army, dam, cat, bridge = (p.intern(w) for w in ("build", "destroy", "army", "dam", "cat", "bridge"))
    p.accumulate(army, assoc, dam, 2); p.accumulate(army, assoc, cat, 1)
    for cible, fois in ((dam, 3), (bridge, 1)):
        for _ in range(fois): p.event(build, [(agent, army), (patient, cible)])
    p.event(destroy, [(patient, army)])
    # les liens : `assoc`, et la projection des événements (D44 : army →agent→ build 4, army →patient→ destroy 1)
    assert p.exits(army) == (sorted([(assoc, 2, 3), (agent, 1, 4), (patient, 1, 1)]), [(build, agent, patient, 2, 4)])
    assert len(p.exits(army, limit=1)[1]) <= 1
    w = p.open_version(None); p.version_accumulate(w, army, assoc, bridge, 5)
    assert (assoc, 3, 8) in p.exits(army, w)[0] and (assoc, 2, 3) in p.exits(army)[0]
    chemin = os.path.join(tempfile.gettempdir(), "takalaya_py_exits.rkyv"); p.drop_version(w); p.save(chemin)
    assert tk.Archive.open(chemin).exits(army) == p.exits(army); os.remove(chemin)

def test_lectures_plan2():
    """D133, D134 à travers le pont : la ligne d'un fait écrite par l'archive (`Archive.render_rules`, la même que sur la base chargée,
    pour chaque id), le texte d'un nœud (`Archive.render_node`), plusieurs archives (`Archives.render_rules`) ; les calques racines
    (`root_calques`) sur la base, l'archive et plusieurs archives."""
    m = tk.Takalaya("fr", **FAMILIES)
    RENDU = m.vocabulary_id("rendu")
    s = m.declare_schema("schéma:conversation")
    conversation, tour, fait = m.declare_type(s, "conversation"), m.declare_type(s, "tour"), m.declare_type(s, "fait")
    recette, etape = m.declare_type(s, "recette"), m.declare_type(s, "étape")
    sujet, valeur, texte, contenu = (m.declare_role(s, n) for n in ("sujet", "valeur", "attribut:texte", "étape"))
    m.add_rule(fait, RENDU, pour=m.intern("{sujet} = {valeur}"))
    m.add_rule(recette, RENDU, pour=m.intern("{étape/}"))
    m.add_rule(etape, RENDU, pour=m.intern("\\n- {attribut:texte}"))
    calque = m.create_calque(None, conversation, "conversation")
    tour1 = m.create_calque(calque, tour, "tour 1")
    ecrit, _ = m.compound_in(tour1, fait, [(sujet, m.intern("my sister")), (valeur, m.intern("Paule"))], 1)
    source = "- mélanger\n- cuire\n"
    fichier = m.create_calque(None, recette, "crepes.md")
    m.set_source(fichier, source); m.set_span(fichier, fichier, 0, len(source.encode()))
    lignes = []
    for k, mot in enumerate(("mélanger", "cuire"), 1):
        debut = source.encode().index(mot.encode())
        n = m.occurrence_in(fichier, etape, [(texte, m.intern(mot))], fichier, debut - 2, debut + len(mot.encode()))
        m.accumulate(fichier, m.ranked_role(contenu, k), n, 1); lignes.append(n)
    chemin = os.path.join(tempfile.gettempdir(), f"takalaya_py_lectures_{os.getpid()}.rkyv"); m.save(chemin)
    a = tk.Archive.open(chemin)
    assert a.render_rules(ecrit) == m.render_rules(ecrit) == "my sister = Paule"
    assert a.render_rules(ecrit, None) == "my sister = Paule"                     # la signature de Takalaya.render_rules
    try:
        a.render_rules(ecrit, 0); assert False, "une archive n'a pas de version"
    except tk.TakalayaError:
        pass
    assert a.render_rules(fichier) == "- mélanger\n- cuire" and a.render_node(lignes[1]) == "- cuire"
    def rendu(base, n, f):
        try:
            return f(n)
        except tk.TakalayaError as erreur:
            return ("refus", str(erreur))
    for n in range(1, m.allocated()):
        assert rendu(m, n, m.render_rules) == rendu(a, n, a.render_rules), n
        assert rendu(m, n, m.render_node) == rendu(a, n, a.render_node), n
    # les calques racines : conversation, crepes.md, le schéma ; pas tour 1
    racines = m.root_calques()
    assert racines == a.root_calques() == sorted(racines) and calque in racines and fichier in racines and s in racines and tour1 not in racines
    b = tk.Archives.open([chemin, chemin])
    assert tk.Archives.compose(1, calque) in b.root_calques()
    assert b.render_rules(tk.Archives.compose(1, ecrit)) == "my sister = Paule"
    del a, b; os.remove(chemin)

def test_lectures_archive_code():
    """D137 à D141 à travers le pont (1er novembre 2026) : une base de code (un schéma, un projet, un fichier avec son texte, deux appels
    de même forme) ; `parts_ordered` (l'ordre du texte), `form_key` / `form_leaves` / `form_index` (`FormIndex`, sauvé et relu),
    `search_words`, `is_in_calque` et `in_calque_many`, sur `Takalaya`, `Archive` et `Archives` (ids 64 bits, rôles traduits par le nom)."""
    def base(inverse):
        m = tk.Takalaya("en", **FAMILIES)
        s = m.declare_schema("schéma:python")
        types, roles = ["projet", "fichier", "fonction", "nom", "appel", "attribut", "affectation"], ["attribut:nom", "attribut:contexte", "fonction", "objet", "argument", "cible", "valeur"]
        for n in (reversed(types) if inverse else types): m.declare_type(s, n)
        for n in (reversed(roles) if inverse else roles): m.declare_role(s, n)
        T = {n: m.resolve_name_as("vocabulaire", n, s, m.vocabulary_id("type")) for n in types}
        R = {n: m.resolve_name_as("vocabulaire", n, s, m.vocabulary_id("rôle")) for n in roles}
        R["argument#1"], R["cible#1"] = m.ranked_role(R["argument"], 1), m.ranked_role(R["cible"], 1)
        projet = m.create_calque(None, T["projet"], "stdlib"); fichier = m.create_calque(projet, T["fichier"], "log.py")
        texte = "logger = logging.getLogger(__package__)\ndef getLogger(name):\n    return name\ny = mod.func(b)\n"
        m.set_source(fichier, texte)
        lecture, ecriture = m.intern("lecture"), m.intern("écriture")
        def occ(head, parts, debut, longueur): return m.occurrence_in(fichier, head, parts, fichier, debut, debut + longueur)
        def nom(mot, debut, ctx=lecture): return occ(T["nom"], [(R["attribut:nom"], m.intern(mot)), (R["attribut:contexte"], ctx)], debut, len(mot))
        def ligne(cible_mot, objet_mot, func_mot, arg_mot, debut):
            c = nom(cible_mot, debut, ecriture); o = texte.index(objet_mot + ".", debut)
            objet = nom(objet_mot, o); attr = occ(T["attribut"], [(R["objet"], objet), (R["attribut:nom"], m.intern(func_mot)), (R["attribut:contexte"], lecture)], o, len(objet_mot) + 1 + len(func_mot))
            a = texte.index(arg_mot + ")", o); arg = nom(arg_mot, a)
            appel = occ(T["appel"], [(R["fonction"], attr), (R["argument#1"], arg)], o, a + len(arg_mot) + 1 - o)
            return occ(T["affectation"], [(R["cible#1"], c), (R["valeur"], appel)], debut, a + len(arg_mot) + 1 - debut), appel, c, objet, arg
        aff1, appel1, cible1, objet1, arg1 = ligne("logger", "logging", "getLogger", "__package__", 0)
        aff2, appel2, *_ = ligne("y", "mod", "func", "b", texte.index("y = mod"))
        fn = m.create_calque(fichier, T["fonction"], "getLogger"); m.set_span(fn, fichier, texte.index("def "), texte.index("y = mod"))
        m.denote_in_calque(fichier, "logger", cible1)
        return m, dict(s=s, projet=projet, fichier=fichier, fn=fn, aff1=aff1, appel1=appel1, cible1=cible1, objet1=objet1, arg1=arg1, aff2=aff2, appel2=appel2,
                       contexte=R["attribut:contexte"], fonction=R["fonction"], cible_1=R["cible#1"], valeur=R["valeur"], logging=m.id("logging"), lecture=lecture)
    m, n = base(False); m2, n2 = base(True)
    assert n2["contexte"] != n["contexte"]                                     # les ids du schéma diffèrent entre les deux bases
    # D140 : l'ordre du texte — la cible avant la valeur, puis `dans` et `octet`
    po = m.parts_ordered(n["aff1"])
    assert po[0] == (n["cible_1"], n["cible1"]) and po[1] == (n["valeur"], n["appel1"]) and len(po) == len(m.parts(n["aff1"]))
    assert {r for r, _ in po[2:]} == {m.vocabulary_id("dans"), m.vocabulary_id("octet")} and m.parts_ordered(n["logging"]) == []
    # D138 : la forme — deux appels `mod.func(arg)` : même clé ; les feuilles dans l'ordre du texte ; l'index
    k = m.form_key(n["appel1"], [n["contexte"]])
    assert k is not None and k == m.form_key(n["appel2"], [n["contexte"]]) and k != m.form_key(n["aff1"], [n["contexte"]]) and m.form_key(n["logging"], []) is None
    assert m.form_leaves(n["appel1"], [n["contexte"]]) == [n["logging"], m.id("getLogger"), m.id("__package__")]
    assert m.form_leaves(n["appel1"], [])[:2] == [n["logging"], n["lecture"]]
    idx = m.form_index([n["contexte"]])
    assert idx.key_of(n["appel1"]) == k and idx.nodes_of_form(k) == [n["appel1"], n["appel2"]] and idx.nodes_of_form(k, 1) == [n["appel1"]]
    assert idx.count_of_form(k) == 2 and idx.key_of(n["logging"]) is None and idx.fixed_role_names() == ["attribut:contexte"] and len(idx) == sum(1 for i in range(1, m.allocated()) if m.is_compound(i))
    assert m2.form_key(n2["appel1"], [n2["contexte"]]) == k                   # la même clé dans l'autre base : des noms, pas des ids
    # D139 : la recherche par mot
    hits = m.search_words("logger")
    assert (n["fichier"], n["cible1"], "logger") in hits and (n["fichier"], n["fn"], "getLogger") in hits and (None, m.id("getLogger"), "getLogger") in hits
    assert hits[0][2] == "logger" and m.search_words("logger", 1) == hits[:1] and m.search_words("") == [] and m.search_words("logg") == []
    # D141 : l'appartenance
    assert m.in_calque_many([n["appel1"], n["fn"], n["projet"], n["s"], n["logging"]], n["fichier"]) == [True, True, False, False, False]
    # l'archive : les mêmes réponses ; `FormIndex` sauvé et relu
    p = os.path.join(tempfile.gettempdir(), f"takalaya_py_code_{os.getpid()}.rkyv"); m.save(p)
    q = os.path.join(tempfile.gettempdir(), f"takalaya_py_code2_{os.getpid()}.rkyv"); m2.save(q)
    a = tk.Archive.open(p)
    assert a.parts_ordered(n["aff1"]) == po and a.form_key(n["appel1"], [n["contexte"]]) == k and a.form_leaves(n["appel1"], [n["contexte"]]) == m.form_leaves(n["appel1"], [n["contexte"]])
    assert a.search_words("logger") == hits and a.is_in_calque(n["appel1"], n["projet"]) and not a.is_in_calque(n["appel1"], n["s"])
    assert a.in_calque_many([n["appel1"], n["s"]], n["fichier"]) == [True, False]
    ia = a.form_index([n["contexte"]]); assert ia.nodes_of_form(k) == [n["appel1"], n["appel2"]] and len(ia) == len(idx)
    f = p + ".formes"; ia.save(f); relu = tk.FormIndex.open(f)
    assert relu.nodes_of_form(k) == [n["appel1"], n["appel2"]] and relu.key_of(n["appel2"]) == k and len(relu) == len(ia)
    try: tk.FormIndex.open(f + ".absent"); assert False
    except tk.TakalayaError: pass
    # deux archives (D137) : les lectures de calque par ids globaux ; le rôle de la base 0 lu dans la base 1 par son nom
    b = tk.Archives.open([p, q]); g = lambda i: tk.Archives.compose(1, i)
    assert b.calque_parent(g(n2["fn"])) == g(n2["fichier"]) and b.calque_path(g(n2["appel1"])) == [g(n2["appel1"]), g(n2["fichier"]), g(n2["projet"])]
    assert b.name(b.calque_type(g(n2["fn"]))) == "fonction" and b.calque_members(g(n2["fichier"]), m.calque_type(n["fn"])) == [g(n2["fn"])]
    assert b.resolve_name("getLogger", g(n2["fichier"])) == g(n2["fn"]) and b.resolve_name("getLogger", n["fichier"]) == n["fn"] and b.resolve_name("inconnu", g(n2["fichier"])) is None
    assert b.resolve_name_as("vocabulaire", "fonction", g(n2["s"]), m.vocabulary_id("rôle")) == g(n2["fonction"])
    assert b.denotations("getLogger") == [(n["fichier"], n["fn"]), (g(n2["fichier"]), g(n2["fn"]))]
    assert b.span(g(n2["appel1"])) == (g(n2["fichier"]), 9, 39) and b.span_line(g(n2["aff2"])) == 4 and b.source(g(n2["fichier"])).startswith("logger = ")
    assert b.render_node(g(n2["appel1"])) == "logging.getLogger(__package__)"
    S = FAMILIES["structure"]
    assert b.links_in_family(g(n2["appel1"]), S, n["fonction"]) == b.links_in_family(g(n2["appel1"]), S, g(n2["fonction"])) == [(g(m2.part(n2["appel1"], n2["fonction"])), 1)]
    assert b.sources_in_family(g(n2["appel1"]), S, n["valeur"]) == [g(n2["aff1"])]
    assert b.callers(g(m2.part(n2["appel1"], n2["fonction"])), n["fonction"]) == [(g(n2["appel1"]), g(n2["fichier"]))]
    assert b.is_in_calque(g(n2["appel1"]), g(n2["projet"])) and not b.is_in_calque(g(n2["appel1"]), n["projet"])
    assert b.in_calque_many([n["appel1"], g(n2["appel1"]), n["logging"]], g(n2["fichier"])) == [False, True, False]
    assert b.parts_ordered(g(n2["aff1"]))[0] == (g(n2["cible_1"]), g(n2["cible1"]))
    assert b.form_key(g(n2["appel1"]), [n["contexte"]]) == k and b.form_leaves(g(n2["appel1"]), [n["contexte"]]) == [g(n2["logging"]), g(m2.id("getLogger")), g(m2.id("__package__"))]
    ib = b.form_index([n["contexte"]])
    assert ib.base_count() == 2 and len(ib) == 2 * len(idx) and ib.nodes_of_form(k) == [n["appel1"], n["appel2"], g(n2["appel1"]), g(n2["appel2"])] and ib.nodes_of_form(k, 3)[-1] == g(n2["appel1"])
    assert ib.key_of(g(n2["appel2"])) == k and ib.count_of_form(k) == 4
    ib.save([f, q + ".formes"]); assert tk.FormIndexes.open([f, q + ".formes"]).nodes_of_form(k) == ib.nodes_of_form(k)
    both_hits = b.search_words("logger"); assert len(both_hits) == 2 * len(hits) and both_hits[0] == (n["fichier"], n["cible1"], "logger") and b.search_words("logger", 2) == both_hits[:2]
    # D142, D143, D144, D146 : les noms visibles (base, version, archive, archives, avec un trou), un nœud par son étendue
    visibles = m.visible_names(n["fn"])
    assert visibles == [("getLogger", n["fn"], n["fichier"]), ("logger", n["cible1"], n["fichier"]), ("log.py", n["fichier"], n["projet"])]
    assert all(m.resolve_name(nom, n["fn"]) == noeud for nom, noeud, _ in visibles)
    assert m.visible_names(n["fn"], [n["projet"]]) == [] and m.visible_names(n["fn"], [n["fichier"]]) == [] and m.visible_names(n["logging"]) == []
    assert a.visible_names(n["fn"]) == visibles and b.visible_names(g(n2["fn"])) == [(nom, g(x), g(c)) for nom, x, c in [("getLogger", n2["fn"], n2["fichier"]), ("logger", n2["cible1"], n2["fichier"]), ("log.py", n2["fichier"], n2["projet"])]]
    v = m.open_version(None)
    importe = m.version_occurrence_in(v, n["fn"], m.resolve_name_as("vocabulaire", "nom", n["s"], m.vocabulary_id("type")), [(m.resolve_name_as("vocabulaire", "attribut:nom", n["s"], m.vocabulary_id("rôle")), n["logging"])])
    m.version_denote_in_calque(v, n["fn"], "logging", importe)
    assert m.version_resolve_name(v, "logging", n["fn"]) == importe and m.version_visible_names(v, n["fn"])[0] == ("logging", importe, n["fn"])
    assert m.version_visible_names(v, n["fn"], [n["fn"]]) == visibles[1:] and m.resolve_name("logging", n["fn"]) == n["logging"]   # le trou = la fonction : son nom et son import disparaissent
    assert m.nodes_at(n["fichier"], 0, 39) == [n["aff1"]] and m.nodes_at(n["fichier"], 9, 39) == [n["appel1"]] and m.nodes_at(n["fichier"], 0, 1) == []
    assert a.nodes_at(n["fichier"], 9, 39) == [n["appel1"]] and b.nodes_at(g(n2["fichier"]), 9, 39) == [g(n2["appel1"])]
    del a, b, ia, relu, ib
    for chemin in (p, q, f, q + ".formes"): os.remove(chemin)

def test_vecteurs_voisinage():
    """D147 et D148 à travers le pont (1er novembre 2026, plan de fusion F1) : le vecteur d'un nœud (base, archive, archives, version :
    `vectors_set` / `vectors_get` par lots en `float32`, le fichier `<base>.rkyv.vecteurs`), le voisinage par lots (`neighbors`,
    `neighbors_packed`) sur `Takalaya`, `Archive`, `Archives` et à travers une version."""
    import array, struct
    def mat(*rows): return array.array("f", [x for r in rows for x in r])
    def rows_of(octets, d): v = struct.unpack(f"<{len(octets) // 4}f", octets); return [list(v[i:i + d]) for i in range(0, len(v), d)]
    m = tk.Takalaya("en", **FAMILIES)
    army, dam, cat, build = (m.intern(w) for w in ("army", "dam", "cat", "build"))
    agent, patient, assoc = (m.role(r) for r in ("agent", "patient", "assoc"))
    e, _ = m.compound(build, [(agent, army), (patient, dam)], 3)
    m.accumulate(army, assoc, cat, 1)
    S, T, N = FAMILIES["structure"], FAMILIES["stats"], FAMILIES["nature"]
    # D148 : le voisinage
    out = m.neighbors([army])
    assert out == [(army, agent, build, T), (army, assoc, cat, T), (army, m.vocabulary_id("est"), m.vocabulary_id("notion"), N)]
    assert m.neighbors([army], incoming=True) == out + [(e, agent, army, S)]
    assert m.neighbors([army, dam], families=[S], incoming=True) == [(e, agent, army, S), (e, patient, dam, S)]
    assert m.neighbors([army], families=[T], limit=1) == out[:1] and m.neighbors([999999], incoming=True) == []
    packed = m.neighbors_packed([army], families=[S], incoming=True)
    assert len(packed) == 16 and struct.unpack("<4I", packed) == (e, agent, army, S)
    v = m.open_version(None)
    m.version_accumulate(v, army, assoc, dam, 2)
    assert m.neighbors([army], families=[T], version=v) == [(army, agent, build, T), (army, assoc, dam, T), (army, assoc, cat, T)]
    assert m.neighbors([army], families=[T]) == out[:2]
    # D147 : les vecteurs de base et d'activation
    assert m.vector_dimension() is None and m.vectors_get([army]) == (b"", [False]) and m.vectors_count() == 0
    m.vectors_set([army, dam], mat([1.0] * 4, [2.0, 2.5, -3.0, 0.0]))
    assert m.vector_dimension() == 4 and m.vectors_count() == 2 and m.vector_has(army) and not m.vector_has(cat)
    octets, masque = m.vectors_get([dam, cat, army])
    assert masque == [True, False, True] and rows_of(octets, 4) == [[2.0, 2.5, -3.0, 0.0], [0.0] * 4, [1.0] * 4]
    for mauvais in (lambda: m.vectors_set([cat], mat([1.0] * 3)), lambda: m.vectors_set([999999], mat([1.0] * 4)), lambda: m.vectors_set([cat], mat([1.0] * 4), version=99)):
        try: mauvais(); assert False
        except tk.TakalayaError: pass
    assert m.version_vector_dimension(v) == 4
    m.vectors_set([army], mat([9.0] * 4), version=v)
    assert rows_of(m.vectors_get([army, dam], version=v)[0], 4) == [[9.0] * 4, [2.0, 2.5, -3.0, 0.0]] and rows_of(m.vectors_get([army])[0], 4) == [[1.0] * 4]
    m.commit_version(v); m.vectors_set([army], mat([8.0] * 4), version=v); m.rewind_version(v)
    assert rows_of(m.vectors_get([army], version=v)[0], 4) == [[9.0] * 4]
    assert m.fold_into(v) == 0 and rows_of(m.vectors_get([army])[0], 4) == [[1.0] * 4]           # jetés
    v = m.open_version(None); m.vectors_set([cat], mat([7.0] * 4), version=v); m.fold_into(v, keep_vectors=True)
    assert m.vectors_get([cat])[1] == [True] and m.vectors_count() == 3                             # gardés
    m.vectors_remove(cat); assert m.vectors_count() == 2
    # sauvée à côté de la base ; l'archive la lit en mmap, l'écrit en place ; deux archives
    p = os.path.join(tempfile.gettempdir(), f"takalaya_py_vec_{os.getpid()}.rkyv"); m.save(p)
    assert os.path.isfile(p + ".vecteurs") and open(p + ".vecteurs", "rb").read(8) == b"TKVEC01\0"
    a = tk.Archive.open(p)
    assert a.vectors_path() == p + ".vecteurs" and a.vector_dimension() == 4 and a.vectors_count() == 2 and a.vectors_get([dam, cat, army]) == (octets, masque)
    a.vectors_check()
    assert a.neighbors([army], incoming=True) == m.neighbors([army], incoming=True) and a.neighbors_packed([army], families=[S], incoming=True) == packed
    a.vectors_set([cat], mat([5.0] * 4))
    assert a.vectors_count() == 3 and rows_of(a.vectors_get([cat])[0], 4) == [[5.0] * 4] and tk.Takalaya.load(p).vectors_count() == 3
    q = os.path.join(tempfile.gettempdir(), f"takalaya_py_vec2_{os.getpid()}.rkyv"); m2 = tk.Takalaya("en", **FAMILIES); boat = m2.intern("boat"); m2.save(q)
    b = tk.Archives.open([p, q]); g = lambda i: tk.Archives.compose(1, i)
    assert b.vector_dimension() == 4 and b.vectors_get([g(boat), army])[1] == [False, True]
    b.vectors_set([g(boat)], mat([6.0] * 4)); assert rows_of(b.vectors_get([g(boat)])[0], 4) == [[6.0] * 4]
    assert b.neighbors([army], families=[S], incoming=True) == [(e, agent, army, S)] and len(b.neighbors_packed([army], families=[S], incoming=True)) == 32
    a2 = tk.Archive.open(q)
    assert a2.vector_dimension() == 4 and a2.vectors_count() == 1 and a2.vectors_get([boat])[1] == [True]
    try: tk.Archive.open(p).vectors_set([army], mat([1.0] * 8)); assert False
    except tk.TakalayaError: pass
    del a, a2, b
    for chemin in (p, p + ".vecteurs", q, q + ".vecteurs"): os.remove(chemin)

def test_versions_sur_archive():
    """D149 à travers le pont (1er novembre 2026, plan de fusion F1) : une version posée sur une `Archive` : une occurrence neuve dans une
    fonction, sa dénotation (`version_resolve_name`, `version_visible_names`), un calque créé, un composé retiré, un remplacement rendu
    (`render_node(n, v)`, `render_source(f, v)`), les étapes (`commit_version`, `rewind_version`, `rewind_to`), les vecteurs d'activation, et
    l'export des opérations (`version_operations`) rejoué sur la base chargée : le même texte."""
    import array, struct
    m = tk.Takalaya("en", **FAMILIES)
    s = m.declare_schema("schéma:python")
    for n in ("projet", "fichier", "fonction", "nom", "appel"): m.declare_type(s, n)
    for n in ("attribut:nom", "attribut:contexte", "fonction", "argument"): m.declare_role(s, n)
    T = {n: m.resolve_name_as("vocabulaire", n, s, m.vocabulary_id("type")) for n in ("projet", "fichier", "fonction", "nom", "appel")}
    R = {n: m.resolve_name_as("vocabulaire", n, s, m.vocabulary_id("rôle")) for n in ("attribut:nom", "attribut:contexte", "fonction", "argument")}
    arg1 = m.ranked_role(R["argument"], 1)
    projet = m.create_calque(None, T["projet"], "projet"); a_py = m.create_calque(projet, T["fichier"], "a.py")
    texte = "def f(x):\n    return x\nf(x)\n"; m.set_source(a_py, texte)
    f = m.create_calque(a_py, T["fonction"], "f"); m.set_span(f, a_py, 0, texte.index("f(x)\n")); m.denote_in_calque(a_py, "f", f)
    lecture, x, y = m.intern("lecture"), m.intern("x"), m.intern("y")
    debut = texte.index("f(x)\n")
    arg = m.occurrence_in(a_py, T["nom"], [(R["attribut:nom"], x), (R["attribut:contexte"], lecture)], a_py, debut + 2, debut + 3)
    appel = m.occurrence_in(a_py, T["appel"], [(R["fonction"], f), (arg1, arg)], a_py, debut, debut + 4)
    p = os.path.join(tempfile.gettempdir(), f"takalaya_py_archver_{os.getpid()}.rkyv"); m.save(p); avant = open(p, "rb").read()
    a = tk.Archive.open(p)
    v = a.open_version(a_py); assert v == 0 and a.open_versions() == [0] and a.version_calque(v) == a_py
    nom_y = [(R["attribut:nom"], y), (R["attribut:contexte"], lecture)]
    occ = a.version_occurrence_in(v, f, T["nom"], nom_y)
    assert occ >= a.allocated() and a.version_exists(v, occ) and a.version_head(v, occ) == T["nom"] and a.version_compound_count(v, occ) == 1
    assert (m.vocabulary_id("dans"), f) in a.version_parts(v, occ) and a.version_occurrence_in(v, f, T["nom"], nom_y) != occ
    for mauvais in (lambda: a.open_version(x), lambda: a.version_occurrence_in(v, 999999, T["nom"], nom_y), lambda: a.version_occurrence_in(7, f, T["nom"], nom_y)):
        try: mauvais(); assert False
        except tk.TakalayaError: pass
    assert a.version_resolve_name(v, "y", f) == y
    a.version_denote_in_calque(v, f, "y", occ)
    assert a.version_resolve_name(v, "y", f) == occ and a.version_visible_names(v, f)[0] == ("y", occ, f) and a.resolve_name("y", f) == y
    assert a.version_visible_names(v, f)[1:] == a.visible_names(f) and all(nom != "y" for nom, _, _ in a.version_visible_names(v, f, [f]))
    g = a.version_create_calque(v, a_py, T["fonction"], "g")
    assert a.version_is_calque(v, g) and a.version_calque_parent(v, g) == a_py and a.version_calque_type(v, g) == T["fonction"] and a.version_calque_path(v, g) == [g, a_py, projet]
    assert a.version_resolve_name(v, "g", a_py) == g and a.version_name(v, g) == "g" and a.version_calque_members(v, a_py, T["fonction"]) == [f, g] and a.calque_members(a_py, T["fonction"]) == [f]
    a.version_accumulate(v, g, arg1, occ, 2)
    assert a.version_weight(v, g, arg1, occ) == 2 and a.version_links_typed(v, g) == [(arg1, occ, 2)] and a.version_neighbors(v, [g], families=[FAMILIES["stats"]]) == [(g, arg1, occ, FAMILIES["stats"])]
    a.version_set(v, g, arg1, occ, 0); assert a.version_weight(v, g, arg1, occ) == 0
    a.version_retire(v, appel); assert a.version_compound_count(v, appel) == 0 and a.compound_count(appel) == 1 and a.version_exits(v, f)[1] == [] and a.exits(f)[1] != []
    a.version_set_text(v, occ, "y"); a.version_replace(v, arg, occ)
    assert a.render_node(appel, v) == "f(y)" and a.render_node(appel) == "f(x)" and a.render_source(a_py, v) == texte.replace("f(x)\n", "f(y)\n") and a.render_source(a_py) == texte
    assert a.version_span(v, occ) == a.span(arg)
    a.version_vectors_set(v, [occ, f], array.array("f", [1.0] * 4 + [2.0] * 4))
    assert a.version_vector_dimension(v) == 4 and a.version_vectors_get(v, [f, occ, g])[1] == [True, True, False] and a.vectors_get([f]) == (b"", [False])
    assert struct.unpack("<8f", a.version_vectors_get(v, [f, occ])[0]) == (2.0,) * 4 + (1.0,) * 4
    a.commit_version(v); assert a.version_step_count(v) == 1
    a.version_set_text(v, occ, "z"); assert a.render_node(appel, v) == "f(z)"
    a.rewind_version(v); assert a.render_node(appel, v) == "f(y)"
    a.rewind_to(v, 0); assert not a.version_exists(v, occ) and a.render_source(a_py, v) == texte and a.version_operations(v) == []
    try: a.rewind_to(v, 3); assert False
    except tk.TakalayaError: pass
    # l'export rejoué sur la base chargée : le même texte
    v3 = a.open_version(a_py); occ3 = a.version_occurrence_in(v3, f, T["nom"], nom_y)
    a.version_denote_in_calque(v3, f, "y", occ3); a.version_set_text(v3, occ3, "y"); a.version_replace(v3, arg, occ3)
    ops = a.version_operations(v3)
    assert [o["op"] for o in ops] == ["occurrence_in", "denote_in_calque", "set_text", "replace"] and ops[0]["node"] == occ3 and ops[0]["parts"] == nom_y and ops[3] == {"op": "replace", "old": arg, "new": occ3}
    m2 = tk.Takalaya.load(p); tv = m2.open_version(a_py); ids = {}
    for o in ops:
        if o["op"] == "occurrence_in": ids[o["node"]] = m2.version_occurrence_in(tv, ids.get(o["calque"], o["calque"]), o["head"], [(r, ids.get(n, n)) for r, n in o["parts"]])
        elif o["op"] == "denote_in_calque": m2.version_denote_in_calque(tv, o["calque"], o["text"], ids[o["node"]])
        elif o["op"] == "set_text": m2.version_set_text(tv, ids[o["node"]], o["text"])
        elif o["op"] == "replace": m2.version_replace(tv, o["old"], ids[o["new"]])
    assert m2.render_source(a_py, tv) == a.render_source(a_py, v3) == texte.replace("f(x)\n", "f(y)\n")
    assert open(p, "rb").read() == avant                                      # l'archive est en lecture seule
    a.drop_version(v); assert a.open_versions() == [1]
    del a
    os.remove(p)

def test_lectures_calque():
    """D150 à D154 à travers le pont (2 novembre 2026, les lectures du calque de travail demandées par F2 et F4) : `node_lines` (trois `bytes`
    pour numpy), `names`, `name_keys` / `same_name_edges` / `nodes_with_name`, `neighbors(…, within=, incoming_limit=)` et `incoming_counts`,
    `form_place_values` ; sur `Takalaya`, à travers une version, sur `Archive` (et une version sur l'archive) et sur `Archives`."""
    import struct
    S, T_ = FAMILIES["structure"], FAMILIES["stats"]
    def base(inverse):
        m = tk.Takalaya("en", **FAMILIES)
        s = m.declare_schema("schéma:python")
        types, roles = ["projet", "fichier", "fonction", "nom", "appel"], ["attribut:nom", "attribut:contexte", "fonction", "argument", "corps"]
        for n in (reversed(types) if inverse else types): m.declare_type(s, n)
        for n in (reversed(roles) if inverse else roles): m.declare_role(s, n)
        T = {n: m.resolve_name_as("vocabulaire", n, s, m.vocabulary_id("type")) for n in types}
        R = {n: m.resolve_name_as("vocabulaire", n, s, m.vocabulary_id("rôle")) for n in roles}
        arg1, corps1 = m.ranked_role(R["argument"], 1), m.ranked_role(R["corps"], 1)
        projet = m.create_calque(None, T["projet"], "projet"); a_py = m.create_calque(projet, T["fichier"], "a.py"); b_py = m.create_calque(projet, T["fichier"], "b.py")
        texte = "def f(x):\n    return x\nf(x)\nf(x)\nf(x)\n"; m.set_source(a_py, texte); m.set_source(b_py, "f(x)\n")
        f = m.create_calque(a_py, T["fonction"], "f"); m.set_span(f, a_py, 0, texte.index("f(x)\n")); m.denote_in_calque(a_py, "f", f)
        lecture, x = m.intern("lecture"), m.intern("x")
        x_read = m.occurrence_in(f, T["nom"], [(R["attribut:nom"], x), (R["attribut:contexte"], lecture)], a_py, 21, 22); m.accumulate(f, corps1, x_read, 1)
        appels, args = [], []
        for fichier, debut in [(a_py, i) for i in range(len(texte)) if texte.startswith("f(x)\n", i)] + [(b_py, 0)]:
            arg = m.occurrence_in(fichier, T["nom"], [(R["attribut:nom"], x), (R["attribut:contexte"], lecture)], fichier, debut + 2, debut + 3)
            appels.append(m.occurrence_in(fichier, T["appel"], [(R["fonction"], f), (arg1, arg)], fichier, debut, debut + 4)); args.append(arg)
        return m, dict(s=s, T=T, R=R, arg1=arg1, corps1=corps1, projet=projet, a_py=a_py, b_py=b_py, f=f, x=x, lecture=lecture, x_read=x_read, appels=appels, args=args)
    m, n = base(False); T, R = n["T"], n["R"]
    structure, attributs, noms = [R["fonction"], R["argument"], R["corps"]], [R["attribut:nom"], R["attribut:contexte"]], [R["attribut:nom"]]
    q = dict(structure_roles=structure, attribute_roles=attributs, name_roles=noms, depth_type=T["fichier"])
    # D150 : les lignes, en trois bytes uint32
    ids = [n["f"], n["appels"][0], n["args"][0], n["x_read"], n["a_py"], 999999]
    lignes, attrs, offsets, _ = m.node_lines(ids, **q)
    L = [struct.unpack("<14I", lignes[k * 56:(k + 1) * 56]) for k in range(len(ids))]
    assert len(lignes) == 6 * 56 and len(offsets) == 7 * 4 and struct.unpack("<7I", offsets) == (0, 0, 0, 2, 4, 4, 4)
    f_ = L[0]; assert f_[0] == n["f"] and f_[1] == T["fonction"] and f_[2] == 1 | 2 | 8 | 16 and f_[3:6] == (n["a_py"], m.vocabulary_id("dans"), 0) and f_[6:9] == (1, n["a_py"], 1) and f_[10:14] == (n["f"], n["a_py"], 0, 23)
    appel = L[1]; assert appel[1] == T["appel"] and appel[2] == 1 | 4 | 8 | 16 and appel[3:6] == (0, 0, 0) and appel[6:9] == (1, n["a_py"], 2) and appel[10] == 0
    arg = L[2]; assert arg[1] == T["nom"] and arg[3:6] == (n["appels"][0], R["argument"], 1) and arg[6:9] == (1, n["a_py"], 0) and arg[10] == n["x"]
    A = struct.unpack("<8I", attrs); assert sorted(A[0:4:2]) == sorted([R["attribut:nom"], R["attribut:contexte"]]) and set(A[1:4:2]) == {n["x"], n["lecture"]} and A[4:8] == A[0:4]
    assert L[3][3:6] == (n["f"], R["corps"], 1) and L[3][6] == 2 and L[4][6] == 0 and L[4][3] == n["projet"] and L[5] == (999999,) + (0,) * 13
    assert m.names([n["f"], n["appels"][0], n["x"]]) == ["f", None, "x"]
    # D151 : clés, arêtes, nœuds d'un nom
    k = m.name_keys([n["args"][0], n["x_read"], n["x"], n["f"], n["appels"][0]], name_roles=noms)
    assert k[0] == k[1] == k[2] != 0 and k[3] not in (0, k[0]) and k[4] == 0
    assert m.same_name_edges([n["args"][0], n["f"]], [n["x_read"], n["appels"][0], n["args"][1]], name_roles=noms) == [(n["args"][0], n["x_read"]), (n["args"][0], n["args"][1])]
    assert struct.unpack("<4I", m.same_name_edges_packed([n["args"][0]], [n["x_read"], n["args"][1]], name_roles=noms)) == (n["args"][0], n["x_read"], n["args"][0], n["args"][1])
    assert m.nodes_with_name("x", name_roles=noms, within=n["a_py"]) == sorted([n["x_read"]] + n["args"][:3]) and m.nodes_with_name("f", name_roles=noms) == [n["f"]] and m.nodes_with_name("zzz") == []
    # D152, D153 : neighbors filtré par un sous-arbre, borné sur les entrantes ; les comptes
    tout = m.neighbors([n["f"]], families=[S], incoming=True); assert len(tout) == 5
    assert m.neighbors([n["f"]], families=[S], incoming=True, within=n["a_py"]) == tout[:4] and m.neighbors([n["f"]], families=[S], incoming=True, within=n["b_py"]) == [(n["appels"][3], R["fonction"], n["f"], S)]
    assert m.neighbors([n["f"]], families=[S], incoming=True, incoming_limit=2) == tout[:2] and len(m.neighbors_packed([n["f"]], families=[S], incoming=True, incoming_limit=2)) == 32
    assert m.incoming_counts([n["f"], 999999], families=[S]) == [5, 0] and m.incoming_counts([n["f"]], families=[T_]) == [0]
    # D154 : la valeur la plus fréquente à la place 0 de la forme des appels
    idx = m.form_index([R["attribut:contexte"]]); key = idx.key_of(n["appels"][0])
    assert m.form_place_values(idx, key, 0, [R["attribut:contexte"]], k=3) == ([(n["x"], 4)], 4) and m.form_place_values(idx, key, 1, [R["attribut:contexte"]]) == ([], 4)
    # une version : un composé retiré n'a plus de partie, n'est plus le parent de son argument, ne paraît plus dans les arêtes
    v = m.open_version(n["a_py"]); m.version_retire(v, n["appels"][0])
    lv, _, _, _ = m.node_lines([n["appels"][0], n["args"][0]], version=v, **q); Lv = [struct.unpack("<14I", lv[k * 56:(k + 1) * 56]) for k in range(2)]
    assert Lv[0][2] & 32 and Lv[0][8] == 0 and Lv[1][3] == 0 and m.neighbors([n["f"]], families=[S], incoming=True, version=v, within=n["a_py"]) == [tout[0]] + tout[2:4]
    neuf = m.version_occurrence_in(v, n["a_py"], T["nom"], [(R["attribut:nom"], n["x"]), (R["attribut:contexte"], n["lecture"])])
    assert m.same_name_edges([neuf], [n["args"][1]], name_roles=noms, version=v) == [(neuf, n["args"][1])] and m.same_name_edges([neuf], [n["args"][1]], name_roles=noms) == []
    m.drop_version(v)
    # l'archive : les mêmes réponses ; une version sur l'archive
    p = os.path.join(tempfile.gettempdir(), f"takalaya_py_calque_{os.getpid()}.rkyv"); m.save(p)
    m2, n2 = base(True); p2 = os.path.join(tempfile.gettempdir(), f"takalaya_py_calque2_{os.getpid()}.rkyv"); m2.save(p2)
    a = tk.Archive.open(p); tous = list(range(1, m.allocated()))
    assert a.node_lines(tous, **q) == m.node_lines(tous, **q) and a.names(ids) == m.names(ids) and a.name_keys(tous, name_roles=noms) == m.name_keys(tous, name_roles=noms)
    assert a.same_name_edges(tous, tous, name_roles=noms) == m.same_name_edges(tous, tous, name_roles=noms) and a.nodes_with_name("x", name_roles=noms, within=n["a_py"]) == m.nodes_with_name("x", name_roles=noms, within=n["a_py"])
    assert a.neighbors([n["f"]], families=[S], incoming=True, within=n["a_py"]) == tout[:4] and a.neighbors_packed([n["f"]], families=[S], incoming=True, incoming_limit=2) == m.neighbors_packed([n["f"]], families=[S], incoming=True, incoming_limit=2)
    assert a.incoming_counts(tous) == m.incoming_counts(tous) and a.form_place_values(a.form_index([R["attribut:contexte"]]), key, 0, [R["attribut:contexte"]]) == ([(n["x"], 4)], 4)
    av = a.open_version(n["a_py"]); a.version_retire(av, n["appels"][0])
    assert a.node_lines([n["appels"][0]], version=av, **q)[0] == lv[:56] and a.version_neighbors(av, [n["f"]], families=[S], incoming=True, within=n["a_py"]) == [tout[0]] + tout[2:4]  # D157 : les drapeaux de version pareils sur l'archive (256 : retiré = touché)
    a.drop_version(av)
    # deux archives : la requête en ids globaux de la base 0, traduite par le nom dans la base 1 ; la clé de nom est l'empreinte du texte
    b = tk.Archives.open([p, p2]); g = lambda i: tk.Archives.compose(1, i)
    gl, ga, go, _ = b.node_lines([g(n2["args"][0]), n["f"]], **q); G = struct.unpack("<28Q", gl)
    assert G[0] == g(n2["args"][0]) and b.name(G[1]) == "nom" and G[3] == g(n2["appels"][0]) and b.name(G[4]) == "argument" and G[5:9] == (1, 1, g(n2["a_py"]), 0) and G[10] == g(n2["x"])
    assert G[14] == n["f"] and G[17] == n["a_py"] and struct.unpack("<3I", go) == (0, 2, 2) and len(ga) == 32
    assert b.same_name_edges([g(n2["args"][0])], [n["args"][0], n["f"]], name_roles=noms) == [(g(n2["args"][0]), n["args"][0])] and b.name_keys([g(n2["f"]), n["f"]], name_roles=noms)[0] == b.name_keys([g(n2["f"]), n["f"]], name_roles=noms)[1]
    assert b.neighbors([g(n2["f"])], families=[S], incoming=True, within=g(n2["b_py"])) == [(g(n2["appels"][3]), g(n2["R"]["fonction"]), g(n2["f"]), S)] and b.incoming_counts([g(n2["f"]), n["f"]], families=[S]) == [5, 5]
    assert sorted(b.nodes_with_name("f", name_roles=noms)) == [n["f"], g(n2["f"])] and b.names([g(n2["f"]), 999999]) == ["f", None]
    del a, b
    for chemin in (p, p2): os.remove(chemin)

def test_lectures_reflexion():
    """D155 à D159 à travers le pont (2 novembre 2026, midi : les lectures demandées par F3, F2-corrections et P4) : le voisinage et les lignes
    d'une version de la base chargée, faits de P4 compris (`version_neighbors`, `node_lines(version=)`, `names(version=)`) ; les noms vus par une
    version (`name_keys(version=)`, `nodes_with_name(version=)`, `name_key_of_text`) ; `node_lines` complété (`incoming_roles`, `short_texts`,
    drapeaux 64 / 128 / 256) ; `fork_version` ; `version_parts_alive` / `version_dead_parts`."""
    import struct
    S = FAMILIES["structure"]
    m = tk.Takalaya("en", **FAMILIES)
    s = m.declare_schema("schéma:python")
    for n_ in ("projet", "fichier", "fonction", "nom", "appel"): m.declare_type(s, n_)
    for n_ in ("attribut:nom", "attribut:contexte", "fonction", "argument", "corps"): m.declare_role(s, n_)
    T = {n_: m.resolve_name_as("vocabulaire", n_, s, m.vocabulary_id("type")) for n_ in ("projet", "fichier", "fonction", "nom", "appel")}
    R = {n_: m.resolve_name_as("vocabulaire", n_, s, m.vocabulary_id("rôle")) for n_ in ("attribut:nom", "attribut:contexte", "fonction", "argument", "corps")}
    arg1, corps1 = m.ranked_role(R["argument"], 1), m.ranked_role(R["corps"], 1)
    projet = m.create_calque(None, T["projet"], "projet"); a_py = m.create_calque(projet, T["fichier"], "a.py")
    texte = "def f(x):\n    return x\nf(x)\nf(x)\nf(x)\n"; m.set_source(a_py, texte)
    f = m.create_calque(a_py, T["fonction"], "f"); m.set_span(f, a_py, 0, texte.index("f(x)\n")); m.denote_in_calque(a_py, "f", f)
    lecture, x = m.intern("lecture"), m.intern("x")
    x_read = m.occurrence_in(f, T["nom"], [(R["attribut:nom"], x), (R["attribut:contexte"], lecture)], a_py, 21, 22); m.accumulate(f, corps1, x_read, 1)
    appels, args = [], []
    for debut in [i for i in range(len(texte)) if texte.startswith("f(x)\n", i)]:
        arg = m.occurrence_in(a_py, T["nom"], [(R["attribut:nom"], x), (R["attribut:contexte"], lecture)], a_py, debut + 2, debut + 3)
        appels.append(m.occurrence_in(a_py, T["appel"], [(R["fonction"], f), (arg1, arg)], a_py, debut, debut + 4)); args.append(arg)
    # le schéma de la réflexion, comme `poc/reflexion/environnement.py` (Journal) : des faits dans une version à ids propres posée sur `tâches`
    sr = m.declare_schema("schéma:réflexion")
    for n_ in ("tâches", "tâche", "note", "valeur_locale"): m.declare_type(sr, n_)
    for n_ in ("sorte", "cible", "valeur", "nom"): m.declare_role(sr, n_)
    TR = {n_: m.resolve_name_as("vocabulaire", n_, sr, m.vocabulary_id("type")) for n_ in ("tâches", "tâche", "note", "valeur_locale")}
    RR = {n_: m.resolve_name_as("vocabulaire", n_, sr, m.vocabulary_id("rôle")) for n_ in ("sorte", "cible", "valeur", "nom")}
    tous = m.create_calque(None, TR["tâches"], "tâches")
    tv = m.open_version(tous, own_ids=True); cv = m.open_version(a_py, own_ids=True)
    tache = m.version_create_calque(tv, tous, TR["tâche"], "tâche:1")
    note, _ = m.version_compound_in(tv, tache, TR["note"], [(RR["sorte"], m.intern("hypothèse")), (RR["cible"], appels[0]), (RR["valeur"], x)], 1)
    locale, _ = m.version_compound_in(tv, tache, TR["valeur_locale"], [(RR["nom"], x), (RR["valeur"], m.intern("1")), (RR["cible"], f)], 1)
    assert note >= 2 ** 31 and tache >= 2 ** 31
    # D155 : le voisinage de la version, les faits compris ; la base et la version du code ne les voient pas
    sortantes = m.version_neighbors(tv, [note], families=[S])
    assert (note, RR["cible"], appels[0], S) in sortantes and all(src == note for src, _, _, _ in sortantes) and len(sortantes) == 5  # tête, 3 parties, dans
    assert m.neighbors([note], incoming=True) == [] and m.version_neighbors(cv, [note], incoming=True) == []
    base_in = m.neighbors([appels[0]], families=[S], incoming=True)
    assert m.version_neighbors(tv, [appels[0]], families=[S], incoming=True) == base_in + [(note, RR["cible"], appels[0], S)]
    assert m.neighbors([appels[0]], families=[S], incoming=True, version=tv) == m.version_neighbors(tv, [appels[0]], families=[S], incoming=True)
    assert len(m.version_neighbors_packed(tv, [note], families=[S])) == 5 * 16
    assert m.incoming_counts([appels[0], f], families=[S], version=tv) == [c + 1 for c in m.incoming_counts([appels[0], f], families=[S])]
    assert m.version_incoming_counts(tv, [appels[0]], families=[S]) == m.incoming_counts([appels[0]], families=[S], version=tv)
    q = dict(structure_roles=[R["fonction"], R["argument"], R["corps"]] + list(RR.values()), attribute_roles=[R["attribut:nom"]], name_roles=[R["attribut:nom"]], depth_type=T["fichier"])
    lignes, attrs, offsets, entrantes = m.node_lines([note, locale, tache, f, 999999999], version=tv, incoming_roles=[R["fonction"], RR["cible"]], **q)
    L = [struct.unpack("<14I", lignes[k * 56:(k + 1) * 56]) for k in range(5)]
    assert L[0][1] == TR["note"] and L[0][2] & (1 | 4 | 64) == 1 | 4 | 64 and L[0][7] == tache and L[0][8] == 3
    assert L[1][1] == TR["valeur_locale"] and L[1][8] == 3 and L[2][1] == TR["tâche"] and L[2][2] & (2 | 64) == 2 | 64 and L[2][10] == tache
    assert L[3][2] & 64 == 0 and L[4] == (999999999,) + (0,) * 13
    assert struct.unpack("<10I", entrantes) == (0, 0, 0, 0, 0, 0, 3, 1, 0, 0)  # f : 3 appels, 1 fait `cible` (la valeur locale) ; les autres rien
    assert m.version_node_lines(tv, [note, locale, tache, f, 999999999], incoming_roles=[R["fonction"], RR["cible"]], **q) == (lignes, attrs, offsets, entrantes)
    assert m.names([tache, x, note], version=tv) == ["tâche:1", "x", None] and m.version_names(tv, [tache]) == ["tâche:1"] and m.names([tache]) == [None]
    # D156 : les noms vus par une version : un nœud neuf de même texte a la même clé qu'un nœud de la base ; la clé d'un texte
    neuf = m.version_occurrence_in(cv, a_py, T["nom"], [(R["attribut:nom"], x), (R["attribut:contexte"], lecture)])
    k = m.name_keys([neuf, args[0], x], name_roles=[R["attribut:nom"]], version=cv)
    assert k[0] == k[1] == k[2] == tk.Takalaya.name_key_of_text("x") == tk.Archive.name_key_of_text("x") == tk.Archives.name_key_of_text("x") != 0
    assert m.name_keys([neuf], name_roles=[R["attribut:nom"]]) == [0] and m.version_name_keys(cv, [neuf], name_roles=[R["attribut:nom"]]) == [k[0]]
    assert m.nodes_with_name("x", name_roles=[R["attribut:nom"]], within=a_py, version=cv) == sorted(m.nodes_with_name("x", name_roles=[R["attribut:nom"]], within=a_py) + [neuf])
    assert m.version_nodes_with_name(cv, "x", name_roles=[R["attribut:nom"]], within=a_py) == m.nodes_with_name("x", name_roles=[R["attribut:nom"]], within=a_py, version=cv)
    g = m.version_create_calque(cv, a_py, T["fonction"], "g")
    assert m.nodes_with_name("g", version=cv) == [g] and m.nodes_with_name("g") == [] and m.name_keys([g], version=cv) == [tk.Takalaya.name_key_of_text("g")]
    # D157 : les entrantes par rôle, les textes courts, les drapeaux de version
    _, _, _, e = m.node_lines([f, args[0]], incoming_roles=[R["fonction"]], **q); assert struct.unpack("<2I", e) == (3, 0)
    assert m.node_lines([f], **q)[3] == b""
    assert m.short_texts([f, appels[0], x, a_py, 999999]) == ["def f(x):", "f(x)", "x", "a.py", None] and m.short_texts([f], width=5) == ["def …"]
    y = m.version_occurrence_in(cv, a_py, T["nom"], [(R["attribut:nom"], m.intern("y")), (R["attribut:contexte"], lecture)]); m.version_set_text(cv, y, "y")
    assert m.short_texts([y, g, f], version=cv) == ["y", "g", "def f(x):"] and m.short_texts([y, g]) == [None, None]
    m.version_replace(cv, args[1], y); m.version_accumulate(cv, f, corps1, y, 1)
    lv, _, _, _ = m.node_lines([y, args[1], f, appels[0]], version=cv, **q); Lv = [struct.unpack("<14I", lv[k * 56:(k + 1) * 56])[2] for k in range(4)]
    assert Lv[0] & (64 | 128) == 64 and Lv[1] & (64 | 128) == 128 and Lv[2] & (64 | 128 | 256) == 256 and Lv[3] & (64 | 128 | 256) == 0
    # D158 : la fourche : l'essai voit la tête de la tâche et diverge
    avant = m.render_source(a_py, cv); assert avant.count("f(y)") == 1
    w = m.fork_version(cv)
    assert w != cv and m.render_source(a_py, w) == avant and m.version_exists(w, y) and m.version_exists(w, g) and m.version_has_own_ids(w)
    m.version_retire(w, appels[2]); z = m.version_occurrence_in(w, a_py, T["nom"], [(R["attribut:nom"], x), (R["attribut:contexte"], lecture)])
    assert m.version_compound_count(w, appels[2]) == 0 and m.version_compound_count(cv, appels[2]) == 1 and not m.version_exists(cv, z) and (z >> 24) != (y >> 24)
    h = m.version_create_calque(cv, a_py, T["fonction"], "h"); assert not m.version_exists(w, h)
    m.drop_version(w); assert m.render_source(a_py, cv) == avant and m.version_exists(cv, h)
    for mauvais in (lambda: m.fork_version(77), lambda: m.version_parts_alive(55, note), lambda: m.version_neighbors(99, [note])):
        try: mauvais(); assert False
        except tk.TakalayaError: pass
    # D159 : une partie de fait suit la vie de sa cible : une note sur `y` (né dans la version du code) meurt au `rewind_version` du code
    note2, _ = m.version_compound_in(tv, tache, TR["note"], [(RR["sorte"], m.intern("étape")), (RR["cible"], y), (RR["valeur"], m.intern("1"))], 1)
    assert (RR["cible"], y, True) in m.version_parts_alive(tv, note2) and m.version_dead_parts(tv, [note, locale, note2]) == []
    m.rewind_version(cv)
    assert (RR["cible"], y, False) in m.version_parts_alive(tv, note2) and m.version_dead_parts(tv, [note, locale, note2]) == [(note2, RR["cible"], y)]
    assert (RR["cible"], appels[0], True) in m.version_parts_alive(tv, note) and any(r == RR["cible"] for r, _ in m.version_parts(tv, note2))
    # l'archive et plusieurs archives : les mêmes entrantes et textes courts que la base
    p = os.path.join(tempfile.gettempdir(), f"takalaya_py_reflexion_{os.getpid()}.rkyv"); m.save(p)
    a = tk.Archive.open(p); ids = list(range(1, m.allocated()))
    assert a.short_texts(ids) == m.short_texts(ids) and a.node_lines(ids, incoming_roles=[R["fonction"]], **q) == m.node_lines(ids, incoming_roles=[R["fonction"]], **q)
    av = a.open_version(a_py); ay = a.version_occurrence_in(av, a_py, T["nom"], [(R["attribut:nom"], x), (R["attribut:contexte"], lecture)]); a.version_set_text(av, ay, "x")
    ag = a.version_create_calque(av, a_py, T["fonction"], "g")
    assert a.names([ag, ay, f], version=av) == ["g", "x", "f"] and a.name_keys([ay, args[0]], name_roles=[R["attribut:nom"]], version=av)[0] == k[0] and a.short_texts([ag, ay, f], version=av) == ["g", "x", "def f(x):"]
    assert ay in a.nodes_with_name("x", name_roles=[R["attribut:nom"]], within=a_py, version=av) and a.nodes_with_name("g", version=av) == [ag] and a.incoming_counts([x], version=av)[0] == a.incoming_counts([x])[0] + 1
    assert struct.unpack("<14I", a.node_lines([ag], version=av, **q)[0])[2] & (2 | 64) == 2 | 64
    a.drop_version(av)
    b = tk.Archives.open([p, p]); g1 = lambda i: tk.Archives.compose(1, i)
    assert b.short_texts([f, g1(appels[0]), 7 << 40]) == ["def f(x):", "f(x)", None] and struct.unpack("<2I", b.node_lines([f, g1(f)], incoming_roles=[R["fonction"]])[3]) == (3, 3)
    del a, b; os.remove(p)

def test_lectures_tuteurs():
    """D160 à D175 à travers le pont (3 novembre 2026 : les lectures demandées par les tuteurs de Cortex) : `callers` par un lien compté,
    `source_of`, `find_in`, `links_top`, `name_uses` / `unread_names` (base, version, archive), `form_place_values_where`, `sequence_form_key`
    / `body_window_keys`, la clé souple et `named_in_order`, `spectrum_scores` / `reachers`, `version_write_key`, `relation_values`,
    `attached_values`, `structure_parents`."""
    S, ST = FAMILIES["structure"], FAMILIES["stats"]
    m = tk.Takalaya("en", **FAMILIES)
    s = m.declare_schema("schéma:python")
    types = ("projet", "fichier", "fonction", "nom", "appel", "parent")
    roles = ("attribut:nom", "attribut:contexte", "fonction", "argument", "corps", "appelle", "référence", "exécute", "suivi_de", "enfant", "pere", "pays")
    for n_ in types: m.declare_type(s, n_)
    for n_ in roles: m.declare_role(s, n_)
    T = {n_: m.resolve_name_as("vocabulaire", n_, s, m.vocabulary_id("type")) for n_ in types}
    R = {n_: m.resolve_name_as("vocabulaire", n_, s, m.vocabulary_id("rôle")) for n_ in roles}
    arg1, corps1, corps2 = m.ranked_role(R["argument"], 1), m.ranked_role(R["corps"], 1), m.ranked_role(R["corps"], 2)
    projet = m.create_calque(None, T["projet"], "projet"); a_py = m.create_calque(projet, T["fichier"], "a.py")
    texte = "def f(x):\n    return x\nf(x)\nf(x)\nf(x)\n"; m.set_source(a_py, texte)
    f = m.create_calque(a_py, T["fonction"], "f"); m.set_span(f, a_py, 0, texte.index("f(x)\n")); m.denote_in_calque(a_py, "f", f)
    lecture, ecriture, x, y = m.intern("lecture"), m.intern("écriture"), m.intern("x"), m.intern("y")
    x_read = m.occurrence_in(f, T["nom"], [(R["attribut:nom"], x), (R["attribut:contexte"], lecture)], a_py, 21, 22); m.accumulate(f, corps1, x_read, 1)
    y_write = m.occurrence_in(f, T["nom"], [(R["attribut:nom"], y), (R["attribut:contexte"], ecriture)], a_py, 14, 15); m.accumulate(f, corps2, y_write, 1)
    sx, sy = m.intern_in_calque(f, "x", None), m.intern_in_calque(f, "y", None)
    m.accumulate(x_read, R["référence"], sx, 1); m.accumulate(y_write, R["référence"], sy, 1)
    appels = []
    for debut in [i for i in range(len(texte)) if texte.startswith("f(x)\n", i)]:
        arg = m.occurrence_in(a_py, T["nom"], [(R["attribut:nom"], x), (R["attribut:contexte"], lecture)], a_py, debut + 2, debut + 3)
        appels.append(m.occurrence_in(a_py, T["appel"], [(R["fonction"], x), (arg1, arg)], a_py, debut, debut + 4)); m.accumulate(appels[-1], R["appelle"], f, 1)
    # D160 : `callers` par le lien compté `appelle` (la partie `fonction` est un nom, pas la fonction)
    assert m.callers(f, R["appelle"]) == [(a, a_py) for a in appels] and m.callers(f, R["fonction"]) == []
    # D161, D163
    assert m.source_of(f) == "def f(x):\n    return x\n" and m.source(f) is None and m.source_of(a_py) == texte and m.source_of(x) is None
    ctx, (split, lower, upper) = m.intern("ctx"), [m.intern(w) for w in ("split", "lower", "upper")]
    for cible, n_ in ((split, 9), (lower, 5), (upper, 1)): m.accumulate(ctx, R["suivi_de"], cible, n_)
    cleo, anti, egypte = m.intern("cleo"), m.intern("anti"), m.intern("egypt")
    ev, _ = m.compound_in(projet, T["parent"], [(R["enfant"], cleo), (R["pere"], anti)], 2); m.add_provenance(ev, a_py); m.accumulate(cleo, R["pays"], egypte, 3)
    assert m.find(T["parent"], [(R["enfant"], cleo), (R["pere"], anti)]) is None and m.find_in(projet, T["parent"], [(R["enfant"], cleo), (R["pere"], anti)]) == ev
    # D164
    assert m.links_top(ctx, ST, R["suivi_de"], 2) == [(split, 9), (lower, 5)] and m.links_top(ctx, ST, R["suivi_de"]) == [(split, 9), (lower, 5), (upper, 1)]
    # D165, D166
    u = m.name_uses([sx, sy], R["référence"], R["attribut:contexte"])
    assert u == [(sx, x_read, lecture, a_py, 21, 2), (sy, y_write, ecriture, a_py, 14, 2)], u
    assert m.unread_names(f, R["référence"], R["attribut:contexte"], [lecture]) == [("y", sy, 1)]
    v = m.open_version(None, False); m.version_retire(v, x_read)
    assert m.unread_names(f, R["référence"], R["attribut:contexte"], [lecture], version=v) == [("y", sy, 1)]  # x n'a plus aucun usage : ni lu ni écrit
    assert m.name_uses([sx], R["référence"], R["attribut:contexte"], version=v) == []
    # D167
    index = m.form_index([R["attribut:contexte"]]); key = index.key_of(appels[0])
    assert m.form_place_values_where(index, key, 1, [R["attribut:contexte"]], conditions=[(0, x)]) == ([(x, 3)], 3)
    assert m.form_place_values_where(index, key, 1, [R["attribut:contexte"]], conditions=[(0, y)]) == ([], 0)
    # D168, D169
    assert m.sequence_form_key(appels[:2], [R["attribut:contexte"]]) == m.sequence_form_key(appels[1:], [R["attribut:contexte"]])
    kids, keys = m.body_window_keys(f, R["corps"], 1, [R["attribut:contexte"]]); assert kids == [x_read, y_write] and len(keys) == 2
    assert tk.Takalaya.loose_key_of_text("DEFAULT_VALUE") == tk.Archive.loose_key_of_text("defaultValue") != 0
    assert [n_ for n_, _, _ in m.named_in_order(f, [R["attribut:nom"]])] == [f, y_write, x_read]
    # D170
    g = m.create_calque(a_py, T["fonction"], "g"); ta = m.create_calque(a_py, T["fonction"], "test_a"); tb = m.create_calque(a_py, T["fonction"], "test_b")
    m.accumulate(ta, R["exécute"], g, 2); m.accumulate(tb, R["exécute"], g, 1); m.accumulate(ta, R["exécute"], f, 1)
    sc = m.spectrum_scores([g, f], R["exécute"], [ta]); assert [(n_, r, v_) for n_, r, v_, _ in sc] == [(f, 1, 0), (g, 1, 1)] and abs(sc[1][3] - 0.7071) < 1e-3
    assert m.reachers(f, R["appelle"], 3) == [(a_py, 1)]
    # D171
    w1, w2 = m.open_version(a_py, False), m.open_version(a_py, False)
    for w in (w1, w2): m.version_occurrence_in(w, a_py, T["appel"], [(R["fonction"], x), (arg1, x)])
    assert m.version_write_key(w1) == m.version_write_key(w2) and m.version_write_key(w1)[1] > 0
    # D172, D173
    rv = m.relation_values([cleo], [R["pays"]], [(T["parent"], [R["enfant"]], [R["pere"]])])
    assert rv == [(egypte, cleo, None, R["pays"], 3, []), (anti, cleo, ev, R["pere"], 2, [a_py])], rv
    assert m.attached_values([cleo]) == [(cleo, R["pays"], egypte, 3), (cleo, ev, anti, 2)]
    # D174 et l'archive : les mêmes lectures
    ids = list(range(1, m.allocated()))
    p = os.path.join(tempfile.gettempdir(), f"takalaya_py_tuteurs_{os.getpid()}.rkyv"); m.save(p)
    a = tk.Archive.open(p)
    assert a.structure_parents(ids) == m.structure_parents(ids) and a.structure_parents([x_read])[0] == (f, corps1)
    assert a.callers(f, R["appelle"]) == m.callers(f, R["appelle"]) and a.source_of(f) == m.source_of(f) and a.find_in(projet, T["parent"], [(R["pere"], anti), (R["enfant"], cleo)]) == ev
    assert a.name_uses([sx, sy], R["référence"], R["attribut:contexte"]) == u and a.unread_names(f, R["référence"], R["attribut:contexte"], [lecture]) == [("y", sy, 1)]
    assert a.relation_values([cleo], [R["pays"]], [(T["parent"], [R["enfant"]], [R["pere"]])]) == rv and a.attached_values([cleo]) == m.attached_values([cleo])
    assert a.links_top(ctx, ST, R["suivi_de"], 1) == [(split, 9)] and a.reachers(f, R["appelle"], 2) == [(a_py, 1)] and a.spectrum_scores([g, f], R["exécute"], [ta]) == sc
    av = a.open_version(None); a.version_retire(av, x_read)
    assert a.unread_names(f, R["référence"], R["attribut:contexte"], [lecture], version=av) == [("y", sy, 1)] and a.name_uses([sx], R["référence"], R["attribut:contexte"], version=av) == [] and a.version_write_key(av)[1] > 0
    assert tk.Archives.open([p]).source_of(f) == m.source_of(f)
    del a; os.remove(p)

for t in (t10_01, t10_02, t10_03, t10_04_scope, t10_05_walk, t10_10, test_archive, test_calques, test_occurrences_et_portee, test_regles_recette, test_rendu, test_ecritures_par_lots, test_ecriture_par_lots_nommes, test_gil_relache, test_reflexion, test_lectures_plan2, test_lectures_archive_code, test_vecteurs_voisinage, test_versions_sur_archive, test_lectures_calque, test_lectures_reflexion, test_lectures_tuteurs): t(); print(t.__name__, "ok")
