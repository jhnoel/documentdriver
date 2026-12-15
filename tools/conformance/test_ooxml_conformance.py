#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = ["lxml"]
# ///
"""Regression tests for differential validation of already-invalid sources.

Copied from docxdriver scripts/test_ooxml_conformance.py (docxdriver git
1ffb0d7afed108a36a25c4a95b489d0fbf7a58bb), with tests for the integrity
check's use of the ctypes table added.
"""
import collections
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import sys
import unittest
import zipfile
from unittest.mock import Mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ooxml_integrity

spec = importlib.util.spec_from_file_location('conformance', Path(__file__).with_name('ooxml-conformance.py'))
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)


class DifferentialErrors(unittest.TestCase):
    def test_sdk_missing_part_kind_is_independent_of_first_target(self):
        validator = gate.SdkValidator.__new__(gate.SdkValidator)
        messages = [
            "InvalidOperationException: Part: /word/footer1.xml doesn't exist in the package. Original Message:Specified part does not exist in the package.",
            "InvalidOperationException: Part: /word/glossary/document.xml doesn't exist in the package. Original Message:Specified part does not exist in the package.",
            'InvalidOperationException: unexpected package corruption',
        ]
        validator.process = Mock(stdin=io.StringIO(), stdout=io.StringIO(''.join(json.dumps({'fatal': m}) + '\n' for m in messages)))
        with tempfile.TemporaryDirectory() as directory:
            validator.scratch = Path(directory)
            first = validator.errors(b'')
            self.assertEqual(first, validator.errors(b''))
            self.assertNotEqual(first, validator.errors(b''))

    def test_partial_repair_unmasks_schema_and_sdk_errors(self):
        old_schema = ('word/document.xml', "Element 'ind': This element is not expected.")
        new_schema = ('word/document.xml', "Element 'spacing': This element is not expected.")
        old_sdk = ('word/document.xml', "sdk Sch_UnexpectedElementContentExpectingComplex: unexpected ind")
        new_sdk = ('word/document.xml', "sdk Sch_UnexpectedElementContentExpectingComplex: unexpected spacing")
        before = collections.Counter({old_schema: 4, old_sdk: 4})
        after = collections.Counter({old_schema: 3, old_sdk: 3, new_schema: 1, new_sdk: 1})
        self.assertFalse(gate.unmasked(after.keys() - before.keys(), before - after))

    def test_new_ordering_error_without_repair_is_reported(self):
        error = ('word/document.xml', "sdk Sch_UnexpectedElementContentExpectingComplex: unexpected spacing")
        self.assertEqual(gate.unmasked({error}, {}), {error})

    def test_xsd_repair_can_expose_sdk_error_while_snapshot_keeps_old_error(self):
        removed = {('word/document.xml', "Element 'ind': This element is not expected.")}
        exposed = {('word/document.xml', 'sdk Sch_UnexpectedElementContentExpectingComplex: unexpected spacing')}
        self.assertFalse(gate.unmasked(exposed, removed))

    def test_repairs_do_not_mask_other_parts_or_error_categories(self):
        removed = {('word/document.xml', "Element 'ind': This element is not expected.")}
        errors = {
            ('word/styles.xml', "Element 'spacing': This element is not expected."),
            ('word/document.xml', 'sdk Sch_AttributeValueDataTypeDetailed: invalid value'),
            ('word/document.xml', 'integrity: relationship footer targets a missing part'),
        }
        self.assertEqual(gate.unmasked(errors, removed), errors)


class IntegrityUsesCtypes(unittest.TestCase):
    RELS = 'http://schemas.openxmlformats.org/package/2006/relationships'
    TYPES = 'http://schemas.openxmlformats.org/package/2006/content-types'
    OFFICE = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships/'
    PML = 'application/vnd.openxmlformats-officedocument.presentationml.'

    def package(self, slide_type):
        return {
            '[Content_Types].xml': (f'<Types xmlns="{self.TYPES}"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
                                    f'<Override PartName="/ppt/presentation.xml" ContentType="{self.PML}presentation.main+xml"/>'
                                    f'<Override PartName="/ppt/slides/slide1.xml" ContentType="{slide_type}"/></Types>').encode(),
            '_rels/.rels': f'<Relationships xmlns="{self.RELS}"><Relationship Id="rId1" Type="{self.OFFICE}officeDocument" Target="ppt/presentation.xml"/></Relationships>'.encode(),
            'ppt/_rels/presentation.xml.rels': f'<Relationships xmlns="{self.RELS}"><Relationship Id="rId1" Type="{self.OFFICE}slide" Target="slides/slide1.xml"/></Relationships>'.encode(),
            'ppt/presentation.xml': b'<p:presentation xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"/>',
            'ppt/slides/slide1.xml': b'<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"/>',
        }

    def test_table_is_loaded_from_ctypes_json(self):
        self.assertEqual(ooxml_integrity.EXPECTED_CONTENT_TYPES[self.OFFICE + 'slide'], {self.PML + 'slide+xml'})

    def test_slide_with_slide_type_is_clean(self):
        self.assertFalse(ooxml_integrity.integrity_errors(self.package(self.PML + 'slide+xml')))

    def test_slide_with_wrong_type_is_reported(self):
        errors = ooxml_integrity.integrity_errors(self.package(self.PML + 'slideLayout+xml'))
        self.assertTrue(any('is not what Office writes for slide parts' in message for _, message in errors), errors)


class StrictSchema(unittest.TestCase):
    """The Strict path: the class-mix kind, the SDK value kinds dropped in a
    Strict package, the cache check, and (with a valid Strict cache) the Strict
    XSD pass reporting a Transitional-only attribute in a Strict part."""
    W = 'http://purl.oclc.org/ooxml/wordprocessingml/main'
    RELS = 'http://schemas.openxmlformats.org/package/2006/relationships'

    def docx(self, ind):
        """A Strict package whose one paragraph has <w:ind ind/>."""
        members = {
            '_rels/.rels': f'<Relationships xmlns="{self.RELS}"><Relationship Id="rId1" Type="{gate.STRICT_OFFICE_DOCUMENT}" Target="word/document.xml"/></Relationships>',
            'word/document.xml': f'<w:document xmlns:w="{self.W}" w:conformance="strict"><w:body><w:p><w:pPr><w:ind {ind}/></w:pPr></w:p><w:sectPr/></w:body></w:document>',
        }
        out = io.BytesIO()
        with zipfile.ZipFile(out, 'w') as package:
            for name, body in members.items():
                package.writestr(name, body)
        return out.getvalue()

    def test_transitional_root_in_strict_package_is_a_kind(self):
        roots = {'word/document.xml': self.W, 'word/header1.xml': 'http://schemas.openxmlformats.org/wordprocessingml/2006/main',
                 '_rels/.rels': self.RELS, 'docProps/core.xml': 'http://schemas.openxmlformats.org/package/2006/metadata/core-properties'}
        self.assertEqual(list(gate.class_mix_errors(roots)), [('word/header1.xml', 'Transitional root namespace http://schemas.openxmlformats.org/wordprocessingml/2006/main in a Strict package')])
        roots.pop('word/document.xml')
        self.assertFalse(gate.class_mix_errors(roots))

    def test_strict_value_kinds(self):
        dropped = ["sdk Sch_AttributeValueDataTypeDetailed: The attribute 'w:top' has invalid value 'Npt'. The string 'Npt' is not a valid 'IntN' value.",
                   "sdk Sch_AttributeValueDataTypeDetailed: The attribute 'w:h' has invalid value 'N.Npt'. The string 'N.Npt' is not a valid 'UIntN' value.",
                   "sdk Sch_AttributeUnionFailedEx: The 'w:w' attribute is invalid - The value 'N%' is not valid according to any of the memberTypes of the union.",
                   "sdk Sch_AttributeValueDataTypeDetailed: The attribute 'w:val' has invalid value 'N'. The Enumeration constraint failed.",
                   "sdk Sch_AttributeValueDataTypeDetailed: The attribute 'w:val' has invalid value 'start'. The Enumeration constraint failed."]
        kept = ["sdk Sch_AttributeValueDataTypeDetailed: The attribute 'w:top' has invalid value 'abc'. The string 'abc' is not a valid 'IntN' value.",
                "sdk Sch_AttributeValueDataTypeDetailed: The attribute 'w:val' has invalid value 'off'. The Enumeration constraint failed.",
                "sdk Sch_UnexpectedElementContentExpectingComplex: The element has unexpected child element 'w:left'.",
                "Element 'w:ind', attribute 'w:left': The attribute 'w:left' is not allowed."]
        self.assertEqual([m for m in dropped + kept if gate.strict_value_kind(m)], dropped)

    def test_strict_package(self):
        with zipfile.ZipFile(io.BytesIO(self.docx('w:start="10pt"'))) as package:
            self.assertTrue(gate.strict_package(package))
        with zipfile.ZipFile(io.BytesIO(IntegrityUsesCtypesPackage())) as package:
            self.assertFalse(gate.strict_package(package))

    def test_cache_must_hash_right(self):
        with tempfile.TemporaryDirectory() as directory:
            self.assertIsNone(gate.strict_schema_dir(directory))
            (Path(directory) / 'xsd').mkdir()
            (Path(directory) / 'xsd' / 'wml.xsd').write_text('<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema"/>')
            self.assertIsNone(gate.strict_schema_dir(directory))

    def test_transitional_attribute_in_strict_part_is_new(self):
        if gate.strict_schema_dir(gate.strict_cache_dir()) is None:
            self.skipTest(gate.STRICT_SKIP_LINE)
        validator = gate.Validator(sdk=False)
        before = validator.schema_errors(self.docx('w:start="10pt"'))
        after = validator.schema_errors(self.docx('w:left="10pt"'))
        self.assertFalse(before)
        new = gate.unmasked(after.keys() - before.keys(), before - after)
        self.assertTrue(any("'{%s}left'" % self.W in message for _, message in new), new)


def IntegrityUsesCtypesPackage():
    """A Transitional package (IntegrityUsesCtypes.package) as zip bytes."""
    out = io.BytesIO()
    with zipfile.ZipFile(out, 'w') as package:
        for name, body in IntegrityUsesCtypes().package(IntegrityUsesCtypes.PML + 'slide+xml').items():
            package.writestr(name, body)
    return out.getvalue()


if __name__ == '__main__':
    unittest.main()
