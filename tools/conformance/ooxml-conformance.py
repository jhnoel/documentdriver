#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = ["lxml"]
# ///
"""Differential ECMA-376 conformance gate for documentdriver outputs.

Adapted from docxdriver scripts/ooxml-conformance.py (docxdriver git
1ffb0d7afed108a36a25c4a95b489d0fbf7a58bb): the three validators and the
differential rule are unchanged; the docx-specific CLI and operation
scenarios are replaced by `pptx apply`.

Every input deck is checked, and every plan is applied to its deck with
`pptx apply`. With --docx, docx outputs are checked too: the plans of
tools/conformance/docx-plans.jsonl (README there), applied with `docx
apply` in track and direct mode to their sources, and `docx create` on
each --docx-create HTML file. The plans on corpus documents need
--docx-corpus. With --docx-corpus and a valid Strict cache,
every Strict document of the corpus (its package relationship to the main
part in the Strict vocabulary) is a source too, for the plans of
tools/conformance/docx-strict-plans.json (the operation families that
write differently in Strict documents), each in both modes. Each input and each output is checked three ways:

- the ECMA-376 Transitional and OPC schemas (lxml), from
  tools/conformance/ooxml-schemas or $OOXML_SCHEMAS; they are not in git,
  so copy them there first; and the ECMA-376 Part 1 5th edition Strict
  schemas for parts in the Strict namespaces (http://purl.oclc.org/ooxml/),
  from the gitignored cache `make ooxml-strict-schema` fills
  ($OOXML_STRICT_SCHEMA, default corpus/ooxml-strict-schema of the main
  checkout; its xsd/ directory, pinned by sha256). In a Strict package a
  part whose root is in a Transitional namespace is an error kind too.
  Without a valid Strict cache Strict parts are not schema-checked: one
  line says so and the exit status is unaffected;
- package and cross-part integrity rules no schema expresses: content types
  Office writes for each relationship type (from internal/ooxml/ctypes via
  ctypes.json), relationship targets and r:id references
  (tools/conformance/ooxml_integrity.py);
- the Open XML SDK validator for the Microsoft 365 format, which also covers
  the Office extension namespaces the XSD pass strips
  (tools/openxml-validator, built here with `dotnet`).

The gate fails when applying a plan introduces an error kind the input did
not already have (a created document has no input: any error fails). Pre-existing invalid content is not ours to fix: errors
already in an input deck are listed as INPUT lines and do not fail the gate.
It also fails if no plan was applied at all.

Inputs, all optional but at least one plan source is needed:

  --decks DIR           the fixture decks (`make conformance` exports them with
                        internal/testdeck); each is checked, and every
                        --fixture-plans plan is applied to it
  --fixture-plans DIR   plans for the fixture decks (default: tools/conformance/plans)
  --pptx-create [PLAN]  `pptx create` without a plan, on tools/conformance/pptx
                        and the help example, and on the plans given, each in
                        two looks; a created deck may have no error at all.
                        Only the Rust program has the command
  --repo-plans DIR      plans (eval/plans) applied to the corpus deck their task
                        names (--tasks DIR, task.json deck.path under --corpus)

    uv run tools/conformance/ooxml-conformance.py --cli bin/documentdriver --decks DIR

Requires uv (lxml comes from the inline script metadata) and the .NET SDK
(10 or later). `--keep-outputs DIR` saves every applied output.
"""
import argparse
import atexit
import collections
from concurrent.futures import ProcessPoolExecutor
import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

from lxml import etree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ooxml_integrity import integrity_errors  # noqa: E402

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SCHEMA_DIR = Path(os.environ.get('OOXML_SCHEMAS', HERE / 'ooxml-schemas'))
SDK_PROJECT = ROOT / 'tools' / 'openxml-validator'
SDK_BUILD = ROOT / 'bin' / 'openxml-validator'
MC = 'http://schemas.openxmlformats.org/markup-compatibility/2006'
# Namespaces of the Office extensions (w14, p14, a16, ...) the XSD pass
# strips; the SDK validator covers them.
OFFICE_EXTENSIONS = 'http://schemas.microsoft.com/office/'
PARSER = etree.XMLParser(resolve_entities=False, no_network=True, load_dtd=False)
SEED_ARGS = ['--seed', '1', '--clock', '2000-01-01T00:00:00Z']
DOCX_CLOCK = ['--clock', '2000-01-01T00:00:00Z']
DOCX_PLANS = HERE / 'docx-plans.jsonl'
XS = 'http://www.w3.org/2001/XMLSchema'
XML_NS = 'http://www.w3.org/XML/1998/namespace'
# The Strict vocabulary's namespaces start with STRICT_PREFIX; in a Strict
# package a part whose root is in a Transitional namespace (one starting
# with TRANSITIONAL_PREFIX that is not OPC's or markup compatibility's,
# which both classes share) is out of class.
STRICT_PREFIX = 'http://purl.oclc.org/ooxml/'
TRANSITIONAL_PREFIX = 'http://schemas.openxmlformats.org/'
SHARED_PREFIXES = ('http://schemas.openxmlformats.org/package/', MC)
STRICT_OFFICE_DOCUMENT = STRICT_PREFIX + 'officeDocument/relationships/officeDocument'
# sha256 of `shasum -a 256 *.xsd` in the Strict cache's xsd/ directory (C
# order), pinned in eval/corpus/fetch-ooxml-strict-schema.sh too.
STRICT_XSDS_SHA256 = '7152b20787080f1209549c82710f7ca3408cb7cd15e46f85863daad8a1566ed6'
STRICT_SKIP_LINE = 'Strict schema check skipped: no valid Strict schema cache (run make ooxml-strict-schema)'
STRICT_PLANS = HERE / 'docx-strict-plans.json'
DOCX_MODES = ['track', 'direct']


def build_sdk_validator():
    """Build tools/openxml-validator (incremental); returns an error or None."""
    if shutil.which('dotnet') is None:
        return ('the .NET SDK is required for Open XML SDK validation: '
                'brew install dotnet (macOS) or https://dotnet.microsoft.com/download')
    result = subprocess.run(['dotnet', 'build', str(SDK_PROJECT), '-c', 'Release', '-o', str(SDK_BUILD), '--nologo', '-v', 'q'],
                            capture_output=True, text=True)
    if result.returncode != 0:
        return 'openxml-validator build failed:\n' + (result.stdout + result.stderr)[-2000:]
    return None


class SdkValidator:
    """One long-lived `dotnet openxml-validator.dll` process per gate worker."""

    def __init__(self):
        self.process = subprocess.Popen(['dotnet', str(SDK_BUILD / 'openxml-validator.dll')], stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, text=True, bufsize=1)
        self.scratch = Path(tempfile.mkdtemp(prefix='conformance-sdk-'))

    def errors(self, data, extension='.pptx'):
        path = self.scratch / ('package' + extension)
        path.write_bytes(data)
        self.process.stdin.write(str(path) + '\n')
        self.process.stdin.flush()
        result = json.loads(self.process.stdout.readline())
        found = collections.Counter()
        if 'fatal' in result:
            message = re.sub(r'\s+', ' ', result['fatal'])
            # The SDK stops at the first missing part. Rewriting relationships
            # can change which existing dangling target it encounters first;
            # integrity_errors separately checks every relationship target.
            message = re.sub(r"Part: /\S+ doesn't exist in the package", "Part: <missing> doesn't exist in the package", message)
            found[('package', 'sdk: cannot open: ' + re.sub(r'\d+', 'N', message))] += 1
        for error in result.get('errors', []):
            message = re.sub(r' List of possible elements expected:.*', '', error['description'])
            found[(error['part'].lstrip('/'), f"sdk {error['id']}: " + re.sub(r'\d+', 'N', message))] += 1
        return found


def strict_cache_dir():
    """The Strict schema cache: $OOXML_STRICT_SCHEMA, else corpus/ooxml-strict-schema
    of the main checkout (go run ./tools/corpusdir). An explicitly set
    $OOXML_STRICT_SCHEMA that points nowhere is a cache miss, never a fallback."""
    env = os.environ.get('OOXML_STRICT_SCHEMA')
    if env is not None:
        return Path(env)
    result = subprocess.run(['go', 'run', './tools/corpusdir'], cwd=ROOT, capture_output=True, text=True, check=True)
    return Path(result.stdout.strip()) / 'ooxml-strict-schema'


def strict_schema_dir(cache):
    """The xsd/ directory of Strict cache `cache` when its XSDs are the pinned ones
    (STRICT_XSDS_SHA256 over their sha256 listing), else None."""
    xsd = Path(cache) / 'xsd'
    files = sorted(xsd.glob('*.xsd'))
    if not files:
        return None
    listing = ''.join(f'{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}\n' for path in files)
    return xsd if hashlib.sha256(listing.encode()).hexdigest() == STRICT_XSDS_SHA256 else None


def strict_compilable(xsd):
    """A private copy of the Strict XSDs in xsd (or None for None) that libxml2
    compiles. ECMA's Strict wml.xsd gives three ST_OnOff attributes
    (beforeAutospacing, afterAutospacing, nlCheck) the default "off", which is not
    an xsd:boolean (Strict's ST_OnOff), so the schema is refused; the copy's
    defaults are false. Nothing else changes, and the cache is never written."""
    if xsd is None:
        return None
    copy = Path(tempfile.mkdtemp(prefix='conformance-strict-xsd-'))
    atexit.register(shutil.rmtree, copy, True)
    for path in xsd.glob('*.xsd'):
        data = re.sub(rb'(type="s:ST_OnOff"[^>]*default=")off"', rb'\1false"', path.read_bytes())
        (copy / path.name).write_bytes(data)
    return copy


class Validator:
    def __init__(self, sdk=True):
        self.paths = {}
        if not any(SCHEMA_DIR.glob('*.xsd')):
            sys.exit(f'ooxml-conformance: no schemas in {SCHEMA_DIR} (not in git; copy them there or set OOXML_SCHEMAS)')
        for path in SCHEMA_DIR.glob('*.xsd'):
            namespace = etree.parse(str(path), PARSER).getroot().get('targetNamespace')
            if namespace:
                self.paths[namespace] = path
        # The Strict namespaces are disjoint from the Transitional ones, so
        # one map serves both: a part is validated by its root's namespace.
        self.strict = strict_compilable(strict_schema_dir(strict_cache_dir()))
        for path in sorted(self.strict.glob('*.xsd')) if self.strict else []:
            namespace = etree.parse(str(path), PARSER).getroot().get('targetNamespace')
            if namespace:
                self.paths[namespace] = path
        self.compiled = {}
        self.sdk = SdkValidator() if sdk else None

    def compile(self, namespace):
        """The schema for root namespace `namespace`. The Strict XSDs import the XML
        namespace without a schemaLocation, so a Strict one is compiled through a
        wrapper that first imports it from the Transitional set's xml.xsd."""
        path = self.paths[namespace]
        if self.strict is None or path.parent != self.strict:
            return etree.XMLSchema(etree.parse(str(path), PARSER))
        xml_xsd = SCHEMA_DIR / 'xml.xsd'
        if not xml_xsd.is_file():
            sys.exit(f'ooxml-conformance: the Strict schemas need {xml_xsd} (the XML namespace schema of the Transitional set)')
        wrapper = (f'<xs:schema xmlns:xs="{XS}">'
                   f'<xs:import namespace="{XML_NS}" schemaLocation="{xml_xsd.resolve().as_uri()}"/>'
                   f'<xs:import namespace="{namespace}" schemaLocation="{path.resolve().as_uri()}"/></xs:schema>')
        return etree.XMLSchema(etree.fromstring(wrapper, PARSER))

    def errors(self, data, extension='.pptx'):
        """Error kinds per part: schema, integrity, and Open XML SDK."""
        found = self.schema_errors(data)
        with zipfile.ZipFile(io.BytesIO(data)) as package:
            found.update(integrity_errors({entry.filename: package.read(entry) for entry in package.infolist()}))
        if self.sdk is not None:
            sdk = self.sdk.errors(data, extension)
            with zipfile.ZipFile(io.BytesIO(data)) as package:
                if strict_package(package):
                    sdk = collections.Counter({kind: n for kind, n in sdk.items() if not strict_value_kind(kind[1])})
            found.update(sdk)
        return found

    def schema_errors(self, data):
        """Schema error kinds per part, after ECMA-376 Part 3 markup-compatibility processing."""
        found = collections.Counter()
        roots = {}
        with zipfile.ZipFile(io.BytesIO(data)) as package:
            for entry in package.infolist():
                if not entry.filename.lower().endswith(('.xml', '.rels')):
                    continue
                try:
                    root = etree.fromstring(package.read(entry), PARSER)
                except etree.XMLSyntaxError as error:
                    found[(entry.filename, 'malformed XML: ' + str(error).splitlines()[0])] += 1
                    continue
                roots[entry.filename] = etree.QName(root).namespace or ''
                for alternate in list(root.iter(f'{{{MC}}}AlternateContent')):
                    parent = alternate.getparent()
                    if parent is None:
                        continue
                    fallback = alternate.find(f'{{{MC}}}Fallback')
                    index = parent.index(alternate)
                    for child in list(fallback) if fallback is not None else []:
                        parent.insert(index, child)
                        index += 1
                    parent.remove(alternate)
                # Snapshot the walk: removing children while iterating skips nodes.
                for element in list(root.iter()):
                    for name in list(element.attrib):
                        namespace = etree.QName(name).namespace or ''
                        if namespace == MC or namespace.startswith(OFFICE_EXTENSIONS):
                            del element.attrib[name]
                    for child in list(element):
                        if isinstance(child.tag, str) and (etree.QName(child).namespace or '').startswith(OFFICE_EXTENSIONS):
                            element.remove(child)
                namespace = etree.QName(root).namespace
                if namespace not in self.paths:
                    continue
                if namespace not in self.compiled:
                    self.compiled[namespace] = self.compile(namespace)
                schema = self.compiled[namespace]
                if not schema.validate(root.getroottree()):
                    for issue in schema.error_log:
                        # The expected-element list depends on the preceding
                        # siblings, so an edit near a pre-existing ordering
                        # error would otherwise read as a new kind.
                        message = re.sub(r' Expected is .*', '', issue.message)
                        found[(entry.filename, re.sub(r'\d+', 'N', message))] += 1
        found.update(class_mix_errors(roots))
        return found


# The Open XML SDK opens a Strict package by renaming its namespaces to the
# Transitional ones and then checks values against Transitional's types, so
# it reports every Strict-only value form, in Word's own Strict files too: a
# universal measure ("72pt", "595.30pt") or a percentage ("50%") where
# Transitional has a count, xsd:boolean's 0, 1, true and false where it
# types the attribute on/off only (w:tblHeader), and start and end where its
# enumeration has left and right only (w:lvlJc). In a Strict package those
# SDK value kinds are dropped; the Strict XSD pass judges the values.
SDK_VALUE_KIND = re.compile(r"sdk (?:Sch_AttributeValueDataTypeDetailed|Sch_AttributeUnionFailedEx|Sch_ElementValueDataTypeDetailed): .*?"
                            r"(?:has invalid value|The value) '([^']*)'(.*)")
STRICT_ONLY_VALUE = re.compile(r'-?N(\.N)?(mm|cm|in|pt|pc|pi|%)')


def strict_value_kind(message):
    """Whether SDK error kind message is about a value only Strict allows
    (SDK_VALUE_KIND, STRICT_ONLY_VALUE, or a boolean, start or end failing an
    enumeration)."""
    match = SDK_VALUE_KIND.match(message)
    if match is None:
        return False
    value, rest = match.groups()
    if STRICT_ONLY_VALUE.fullmatch(value):
        return True
    return value in ('N', 'true', 'false', 'start', 'end') and 'Enumeration constraint failed' in rest


def strict_package(package):
    """Whether ZipFile package is Strict: its package relationship to the main
    part has the Strict type."""
    try:
        rels = etree.fromstring(package.read('_rels/.rels'), PARSER)
    except (KeyError, etree.XMLSyntaxError):
        return False
    return any(rel.get('Type') == STRICT_OFFICE_DOCUMENT for rel in rels)


def class_mix_errors(roots):
    """Error kinds for the parts of a Strict package (one with a part whose root is
    in a Strict namespace) whose root is in a Transitional namespace; `roots` maps
    part names to their root element's namespace."""
    found = collections.Counter()
    if not any(namespace.startswith(STRICT_PREFIX) for namespace in roots.values()):
        return found
    for part, namespace in roots.items():
        if namespace.startswith(TRANSITIONAL_PREFIX) and not namespace.startswith(SHARED_PREFIXES):
            found[(part, f'Transitional root namespace {namespace} in a Strict package')] += 1
    return found




def unmasked(introduced, removed):
    """Drop schema content-model errors an edit merely uncovered.

    Validators report a content-model error and skip the rest of
    it, so repairing an invalid source element (format_table adding the
    missing tblPr of an invalid table) exposes pre-existing errors further
    down the same part. A new "not expected" schema error counts only when
    the edit did not also remove one from that part.
    """
    def content_model(message):
        if message.startswith('sdk Sch_UnexpectedElementContentExpectingComplex:'):
            return 'sdk'
        if not message.startswith(('integrity:', 'sdk')) and 'This element is not expected' in message:
            return 'schema'
        return None
    repaired = {(part, content_model(message)) for part, message in removed if content_model(message)}
    # A tracked edit keeps the old invalid properties in pPrChange. The SDK
    # still counts that snapshot's error, even when XSD reports the repair in
    # the live properties; its newly exposed ordering error has the same cause.
    repaired.update((part, 'sdk') for part, kind in list(repaired) if kind == 'schema')
    return {(part, message) for part, message in introduced if (part, content_model(message)) not in repaired}


_process_validator = None



class Pptx:
    """The pptx CLI, run in a directory (plan paths to images are relative to it)."""

    def __init__(self, binary, cwd):
        self.binary, self.cwd = binary, cwd

    def apply(self, deck, plan, out):
        """Apply `plan` to `deck`, writing `out`; returns None or the reason it was rejected."""
        result = subprocess.run([self.binary, 'pptx', 'apply', str(Path(deck).resolve()), str(Path(plan).resolve()), '-o', str(Path(out).resolve()), *SEED_ARGS],
                                cwd=self.cwd, capture_output=True, text=True)
        if result.returncode != 0 or not Path(out).exists():
            return (result.stderr or result.stdout).strip().splitlines()[0][:300] if (result.stderr or result.stdout).strip() else 'failed'
        return None


_process_validator = None


def check_deck(job):
    """One input deck and its plans, with a private validator and scratch directory."""
    global _process_validator
    label, deck, plans, binary, cwd, keep = job
    if _process_validator is None:
        _process_validator = Validator()
    validator = _process_validator
    work = Path(tempfile.mkdtemp(prefix='conformance-'))
    cli = Pptx(binary, cwd)
    stem = f'{deck.stem}-{hashlib.sha256(str(deck).encode()).hexdigest()[:6]}'
    result = {'label': label, 'input': collections.Counter(), 'applied': [], 'rejected': [], 'failures': []}
    try:
        source = work / 'source.pptx'
        shutil.copyfile(deck, source)
        before = validator.errors(source.read_bytes())
        result['input'] = before
        for name, plan in plans:
            out = work / 'out.pptx'
            out.unlink(missing_ok=True)
            reason = cli.apply(source, plan, out)
            if reason:
                result['rejected'].append((name, reason))
                continue
            result['applied'].append(name)
            after = validator.errors(out.read_bytes())
            if keep:
                shutil.copyfile(out, Path(keep) / f'{stem}--{name}.pptx')
            for kind, message in sorted(unmasked(after.keys() - before.keys(), before - after)):
                result['failures'].append(f'{label}: plan {name} introduced {kind}: {message[:240]}')
        return result
    finally:
        shutil.rmtree(work, ignore_errors=True)


class Docx:
    """The docx CLI."""

    def __init__(self, binary):
        self.binary = binary

    def apply(self, source, plan, out):
        """Apply plan (a JSON file) to source, writing out; returns None or why it was refused."""
        result = subprocess.run([self.binary, 'docx', 'apply', str(source), str(plan), '-o', str(out), *DOCX_CLOCK],
                                capture_output=True, text=True)
        if result.returncode != 0:
            return (result.stderr or result.stdout).strip()[:300] or 'failed'
        if not Path(out).exists():
            # A plan that changes nothing writes nothing: the output is the input.
            shutil.copyfile(source, out)
        return None

    def create(self, html, out):
        result = subprocess.run([self.binary, 'docx', 'create', '--html', str(html), '-o', str(out)], capture_output=True, text=True)
        if result.returncode != 0 or not Path(out).exists():
            return (result.stderr or result.stdout).strip()[:300] or 'failed'
        return None


def check_docx_source(job):
    """One docx source and its sampled plans, each in both modes."""
    global _process_validator
    label, source, plans, binary, keep = job
    if _process_validator is None:
        _process_validator = Validator()
    validator = _process_validator
    work = Path(tempfile.mkdtemp(prefix='conformance-docx-'))
    cli = Docx(binary)
    stem = f'{source.stem}-{hashlib.sha256(str(source).encode()).hexdigest()[:6]}'
    result = {'label': label, 'input': collections.Counter(), 'applied': [], 'rejected': [], 'failures': []}
    try:
        src = work / 'source.docx'
        shutil.copyfile(source, src)
        before = validator.errors(src.read_bytes(), '.docx')
        result['input'] = before
        for name, ops in plans:
            for mode in DOCX_MODES:
                if mode == 'direct':  # redline is of a tracked plan alone
                    ops = [{key: value for key, value in op.items() if key != 'redline'} for op in ops]
                plan = work / 'plan.json'
                plan.write_text(json.dumps({'author': 'Conformance', 'change_mode': mode, 'ops': ops}))
                out = work / 'out.docx'
                out.unlink(missing_ok=True)
                reason = cli.apply(src, plan, out)
                if reason:
                    result['rejected'].append((f'{name} {mode}', reason))
                    continue
                result['applied'].append(f'{name} {mode}')
                after = validator.errors(out.read_bytes(), '.docx')
                if keep:
                    shutil.copyfile(out, Path(keep) / f'{stem}--{name.replace("/", "~")}--{mode}.docx')
                for kind, message in sorted(unmasked(after.keys() - before.keys(), before - after)):
                    result['failures'].append(f'{label}: plan {name} ({mode}) introduced {kind}: {message[:240]}')
        return result
    finally:
        shutil.rmtree(work, ignore_errors=True)


def check_docx_create(job):
    """docx create on one HTML file: the output may have no error at all."""
    global _process_validator
    label, html, binary, keep = job
    if _process_validator is None:
        _process_validator = Validator()
    work = Path(tempfile.mkdtemp(prefix='conformance-create-'))
    result = {'label': label, 'input': collections.Counter(), 'applied': [], 'rejected': [], 'failures': []}
    try:
        out = work / 'created.docx'
        reason = Docx(binary).create(html, out)
        if reason:
            result['failures'].append(f'{label}: create refused: {reason}')
            return result
        result['applied'].append('create')
        if keep:
            shutil.copyfile(out, Path(keep) / f'create--{html.stem}.docx')
        for (part, message), count in sorted(_process_validator.errors(out.read_bytes(), '.docx').items()):
            result['failures'].append(f'{label}: created document has {part}: {message[:240]} (x{count})')
        return result
    finally:
        shutil.rmtree(work, ignore_errors=True)


# The looks `pptx create` makes each deck in: the defaults, and every option.
PPTX_LOOKS = [[], ['--size', '4:3', '--accents', '#C0392B,#1F4E79', '--fonts', 'Georgia,Arial']]


def check_pptx_create(job):
    """pptx create on one plan (None: no plan) in one look: the output may have no
    error at all."""
    global _process_validator
    label, plan, look, binary, cwd, keep = job
    if _process_validator is None:
        _process_validator = Validator()
    work = Path(tempfile.mkdtemp(prefix='conformance-create-'))
    result = {'label': label, 'input': collections.Counter(), 'applied': [], 'rejected': [], 'failures': []}
    try:
        out = work / 'created.pptx'
        run = subprocess.run([binary, 'pptx', 'create', *([str(plan)] if plan else []), '-o', str(out), *look, *SEED_ARGS],
                             capture_output=True, text=True, cwd=cwd)
        if run.returncode != 0:
            result['failures'].append(f'{label}: create refused: {run.stderr.strip()[:300]}')
            return result
        result['applied'].append('create')
        if keep:
            shutil.copyfile(out, Path(keep) / f'{label.replace(" ", "-")}.pptx')
        for (part, message), count in sorted(_process_validator.errors(out.read_bytes()).items()):
            result['failures'].append(f'{label}: created deck has {part}: {message[:240]} (x{count})')
        return result
    finally:
        shutil.rmtree(work, ignore_errors=True)


def load_docx_jobs(args):
    """(label, source, [(plan id, ops)]) for the plans of docx-plans.jsonl: `source` is
    a file of this repository, `corpus` one of --docx-corpus, without which its
    plans are left out; with it a missing file is an error."""
    by_source = collections.defaultdict(list)
    for line in DOCX_PLANS.read_text().splitlines():
        plan = json.loads(line)
        if 'source' in plan:
            source = ROOT / plan['source']
        elif args.docx_corpus:
            source = Path(args.docx_corpus) / plan['corpus']
        else:
            continue
        if not source.exists():
            raise FileNotFoundError(f"{source}, the source of plan {plan['id']}")
        by_source[source].append((plan['id'], plan['ops']))
    return [(f'docx {source.name}', source, plans) for source, plans in sorted(by_source.items())]


def is_strict_docx(path):
    """Whether the package at path is a Strict document: its package relationship
    to the main part has the Strict type. A file that is not a readable zip is not."""
    try:
        with zipfile.ZipFile(path) as package:
            return strict_package(package)
    except (OSError, zipfile.BadZipFile):
        return False


def strict_values(binary, source):
    """The placeholder values of the Strict plans for one document, from `docx read`:
    P, the first body paragraph holding only plain text, and WORD, its first word;
    TABLE when the document has a table (table:1)."""
    result = subprocess.run([binary, 'docx', 'read', str(source)], capture_output=True, text=True)
    if result.returncode != 0:
        return {}
    document = json.loads(result.stdout)
    values = {}
    for pid, text in re.findall(r'<p id="([0-9A-F]{8})"[^>]*>([^<]+)</p>', document.get('markup', '')):
        word = re.search(r'[A-Za-z0-9]+', text)
        if word:
            values['P'], values['WORD'] = pid, word.group(0)
            break
    if document.get('tables'):
        values['TABLE'] = 'table:1'
    return values


def fill(value, values):
    """value with each @NAME placeholder of its strings replaced from values; None
    when a placeholder it uses has no value."""
    if isinstance(value, str):
        missing = False

        def one(match):
            nonlocal missing
            if match.group(1) not in values:
                missing = True
                return match.group(0)
            return values[match.group(1)]
        out = re.sub(r'@([A-Z]+)', one, value)
        return None if missing else out
    if isinstance(value, list):
        out = [fill(v, values) for v in value]
        return None if any(v is None for v in out) else out
    if isinstance(value, dict):
        out = {k: fill(v, values) for k, v in value.items()}
        return None if any(v is None for v in out.values()) else out
    return value


def load_docx_strict_jobs(args, binary):
    """(label, source, [(plan id, ops)]): every Strict document of --docx-corpus with
    the plans of docx-strict-plans.json whose placeholders it can fill."""
    templates = json.loads(STRICT_PLANS.read_text())
    jobs = []
    corpus = Path(args.docx_corpus)
    for source in sorted(corpus.rglob('*.docx')):
        if not is_strict_docx(source):
            continue
        values = strict_values(binary, source)
        plans = [(t['id'], ops) for t in templates if (ops := fill(t['ops'], values)) is not None]
        jobs.append((f'docx strict {source.relative_to(corpus)}', source, plans))
    return jobs


def load_jobs(args):
    """(label, deck, [(plan name, plan path)]) for every deck to check."""
    jobs, skipped = [], []
    if args.decks:
        plans = sorted(Path(args.fixture_plans).glob('*.json'))
        for deck in sorted(Path(args.decks).glob('*.pptx')):
            jobs.append((f'fixture {deck.name}', deck, [(f'{p.stem}', p) for p in plans]))
    if args.repo_plans:
        corpus = Path(args.corpus)
        by_deck = collections.defaultdict(list)
        for plan in sorted(Path(args.repo_plans).glob('*.json')):
            task = Path(args.tasks) / plan.stem / 'task.json'
            deck = corpus / json.loads(task.read_text())['deck']['path']
            if not deck.exists():
                skipped.append(f'{plan.name}: deck {deck.relative_to(corpus)} is not in the corpus')
                continue
            by_deck[deck].append((plan.stem, plan))
        for deck, plans in sorted(by_deck.items()):
            jobs.append((f'corpus {deck.relative_to(corpus)}', deck, plans))
    return jobs, skipped


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--cli', default=str(ROOT / 'bin' / 'documentdriver'))
    parser.add_argument('--decks', help='directory of fixture .pptx decks (and assets/ for plans)')
    parser.add_argument('--fixture-plans', default=str(HERE / 'plans'))
    parser.add_argument('--repo-plans', help='directory of plans whose task names a corpus deck (eval/plans)')
    parser.add_argument('--tasks', default=str(ROOT / 'eval' / 'tasks'))
    parser.add_argument('--corpus', help='corpus directory (decks named by task.json deck.path)')
    parser.add_argument('--jobs', type=int, default=1, help='independent deck workers (default: 1)')
    parser.add_argument('--keep-outputs', metavar='DIR', help='save every applied output to DIR')
    parser.add_argument('--docx', action='store_true', help='also check docx apply and create outputs')
    parser.add_argument('--docx-corpus', help='the docx corpus (DOCX_CORPUS, filled by eval/corpus/fetch-docx.sh), for the plans on corpus files')
    parser.add_argument('--no-docx-strict', action='store_true',
                        help='do not apply docx-strict-plans.json to the Strict documents of --docx-corpus')
    parser.add_argument('--docx-create', nargs='*', default=sorted(str(p) for p in (HERE / 'docx').glob('*.html')),
                        help='HTML files for docx create (default: tools/conformance/docx/*.html)')
    parser.add_argument('--pptx-create', nargs='*', metavar='PLAN',
                        help='check pptx create too, of the Rust program (--cli): without a plan, on tools/conformance/pptx/*.json and on the plans given')
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error('--jobs must be positive')
    if args.repo_plans and not args.corpus:
        parser.error('--repo-plans needs --corpus')
    # Resolve the Strict cache once; workers (spawned processes) inherit it.
    os.environ['OOXML_STRICT_SCHEMA'] = str(strict_cache_dir())
    strict = strict_schema_dir(os.environ['OOXML_STRICT_SCHEMA'])
    if strict is None:
        print(STRICT_SKIP_LINE)
    problem = build_sdk_validator()
    if problem:
        print('FAIL', problem)
        return 1
    keep = str(Path(args.keep_outputs).resolve()) if args.keep_outputs else None
    if keep:
        Path(keep).mkdir(parents=True, exist_ok=True)
    binary = str(Path(args.cli).resolve())
    cwd = str(Path(args.decks).resolve()) if args.decks else str(ROOT)
    loaded, skipped = load_jobs(args)
    jobs = [(label, deck.resolve(), plans, binary, cwd, keep) for label, deck, plans in loaded]

    if args.jobs == 1:
        results = list(map(check_deck, jobs))
    else:
        with ProcessPoolExecutor(max_workers=args.jobs) as pool:
            results = list(pool.map(check_deck, jobs))
    if args.docx:
        docx = binary
        keep_docx = keep
        loaded_docx = load_docx_jobs(args)
        if strict is not None and args.docx_corpus and not args.no_docx_strict:
            loaded_docx += load_docx_strict_jobs(args, docx)
        docx_jobs = [(label, source.resolve(), plans, docx, keep_docx) for label, source, plans in loaded_docx]
        create_jobs = [(f'docx create {Path(h).name}', Path(h).resolve(), docx, keep_docx) for h in args.docx_create]
        if args.jobs == 1:
            results += list(map(check_docx_source, docx_jobs)) + list(map(check_docx_create, create_jobs))
        else:
            with ProcessPoolExecutor(max_workers=args.jobs) as pool:
                results += list(pool.map(check_docx_source, docx_jobs)) + list(pool.map(check_docx_create, create_jobs))
    if args.pptx_create is not None:
        own = [None, *sorted((HERE / 'pptx').glob('*.json')), HERE.parents[1] / 'crates' / 'pptx_cli' / 'src' / 'create_example.json']
        plans = own + [Path(p).resolve() for p in args.pptx_create]
        create_jobs = [(f'pptx create {plan.stem if plan else "no plan"}{" styled" if look else ""}', plan, look, binary,
                        str(HERE / 'pptx'), keep) for plan in plans for look in PPTX_LOOKS]
        if args.jobs == 1:
            results += list(map(check_pptx_create, create_jobs))
        else:
            with ProcessPoolExecutor(max_workers=args.jobs) as pool:
                results += list(pool.map(check_pptx_create, create_jobs))

    failures, applied = [], 0
    for r in results:
        applied += len(r['applied'])
        failures += r['failures']
        print(f"{r['label']}: input has {sum(r['input'].values())} errors in {len(r['input'])} kinds; "
              f"{len(r['applied'])} plans applied, {len(r['rejected'])} rejected, {len(r['failures'])} new error kinds")
        for (part, message), count in sorted(r['input'].items()):
            print(f'  INPUT {part}: {message[:200]} (x{count})')
        for name, reason in r['rejected']:
            print(f'  not applied: {name}: {reason}')
    for line in skipped:
        print('skipped', line)
    if applied == 0:
        failures.append('no plan was applied; nothing was checked')
    for failure in failures:
        print('FAIL', failure)
    print(f'{len(results)} inputs, {applied} outputs checked, {len(failures)} failures')
    return 1 if failures else 0


if __name__ == '__main__':
    sys.exit(main())
