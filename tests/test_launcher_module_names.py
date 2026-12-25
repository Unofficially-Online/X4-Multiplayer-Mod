"""A name asked of another launcher module exists there (24 Dec: the host's resync ended the launcher, netlobby.py asked
savedgames for read_entry, a function nobody ever wrote; Python says so only when the line runs). Source only: nothing is
imported or started."""
import ast
from pathlib import Path
import unittest

LAUNCHER = Path(__file__).resolve().parents[1] / 'src' / 'lockstep' / 'launcher'
SCOPES = (ast.FunctionDef, ast.AsyncFunctionDef, ast.Lambda)


def bound(nodes):
    """The names these nodes bind, functions and classes inside them by name only."""
    names, todo = set(), list(nodes)
    while todo:
        node = todo.pop()
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            names.add(node.name)
            continue
        if isinstance(node, ast.Lambda):
            continue
        if isinstance(node, ast.Name) and isinstance(node.ctx, (ast.Store, ast.Del)):
            names.add(node.id)
        elif isinstance(node, ast.ExceptHandler) and node.name:
            names.add(node.name)
        elif isinstance(node, (ast.Import, ast.ImportFrom)):
            names.update((alias.asname or alias.name).split('.')[0] for alias in node.names)
        elif isinstance(node, (ast.MatchAs, ast.MatchStar)) and node.name:
            names.add(node.name)
        todo.extend(ast.iter_child_nodes(node))
    return names


def module_names(tree):
    """What a module has: its own top level, and what its functions set with `global`."""
    names = bound(tree.body)
    for node in ast.walk(tree):
        if isinstance(node, ast.Global):
            names.update(node.names)
    return names


def modules_imported(nodes, modules):
    """{name here: launcher module} of `from . import x`, `from .. launcher import x` in these nodes (not deeper)."""
    found, todo = {}, list(nodes)
    while todo:
        node = todo.pop()
        if isinstance(node, SCOPES) or isinstance(node, ast.ClassDef):
            continue
        if isinstance(node, ast.ImportFrom) and (node.level == 1 and not node.module
                                                 or (node.module or '').split('.')[-1] == 'launcher'):
            found.update({alias.asname or alias.name: alias.name for alias in node.names if alias.name in modules})
        todo.extend(ast.iter_child_nodes(node))
    return found


def missing(sources):
    """[(module, line, 'other.name')]: attributes read from a launcher module that has no such name."""
    trees = {name: ast.parse(text) for name, text in sources.items()}
    has = {name: module_names(tree) for name, tree in trees.items()}
    found = []

    def look(module, nodes, known):
        for node in nodes:
            if isinstance(node, SCOPES):
                body = [node.body] if isinstance(node, ast.Lambda) else node.body
                arguments = node.args
                own = bound(body) | {a.arg for a in [*arguments.posonlyargs, *arguments.args, *arguments.kwonlyargs,
                                                     *filter(None, (arguments.vararg, arguments.kwarg))]}
                outer = [*arguments.defaults, *filter(None, arguments.kw_defaults), *getattr(node, 'decorator_list', [])]
                look(module, outer, known)
                inner = {name: other for name, other in known.items() if name not in own}
                look(module, body, {**inner, **modules_imported(body, trees)})
                continue
            if isinstance(node, (ast.ListComp, ast.SetComp, ast.DictComp, ast.GeneratorExp)):
                known_here = {name: other for name, other in known.items() if name not in bound([node])}
                look(module, ast.iter_child_nodes(node), known_here)
                continue
            if isinstance(node, ast.Attribute) and isinstance(node.value, ast.Name) and isinstance(node.ctx, ast.Load):
                other = known.get(node.value.id)
                if other and node.attr not in has[other] and not node.attr.startswith('__'):
                    found.append((module, node.lineno, f'{other}.{node.attr}'))
            look(module, ast.iter_child_nodes(node), known)

    for name, tree in trees.items():
        look(name, tree.body, modules_imported(tree.body, trees))
    return sorted(found)


class ModuleNames(unittest.TestCase):
    def test_every_name_asked_of_a_launcher_module_exists(self):
        sources = {path.stem: path.read_text(encoding='utf-8') for path in LAUNCHER.glob('*.py')}
        self.assertGreater(len(sources), 30)
        self.assertEqual(missing(sources), [])

    def test_the_search_finds_one_and_leaves_local_names_alone(self):
        self.assertEqual(missing({
            'games': 'import os\nLIMIT = 3\ndef entry(path):\n    return path\n',
            'lobby': ('from . import games\n'
                      'def good(path):\n    return games.entry(path), games.LIMIT, games.os\n'
                      'def bad(path):\n    from . import games as saved\n    return saved.read_entry(path)\n'
                      'def local(games):\n    return games.anything\n'
                      'def loop(rows):\n    return [games.x for games in rows]\n')}),
            [('lobby', 6, 'games.read_entry')])


if __name__ == '__main__':
    unittest.main()
