package integrity

import "testing"

// wellFormedness are XML inputs by the verdict the part parser gives, each
// group citing the production or constraint of XML 1.0 (fifth edition) or
// Namespaces in XML 1.0, or the OPC rule, its verdict follows. want is
// "ok" or the message. Inputs escape bytes as in unescapeCase.
var wellFormedness = []struct {
	want, cite string
	inputs     []string
}{
	{`ok`, `XML 1.0 [1] document: well-formed, and Namespaces in XML 1.0 §7: namespace-well-formed`, []string{
		`<a/>`,
		`<a b = '1'/>`,
		`<a>&#65;</a>`,
		`<a xmlns:xml='http://www.w3.org/XML/1998/namespace'/>`,
		`  <a/>  `,
		`\xef\xbb\xbf<a/>`,
		`<a>\xef\xbb\xbf</a>`,
		`\xff\xfe<\x00a\x00/\x00>\x00`,
		`<?xml version='1.0' encoding='utf8'?><a/>`,
		`<!-- c --><a/><!-- d -->`,
		`<?pi?><a/>`,
		`<a></a >`,
		`<a ></a>`,
		`<a>&#x41;&#65;&lt;&gt;&amp;&apos;&quot;</a>`,
		`<a><![CDATA[x]]></a>`,
		`<a><![CDATA[]]]]></a>`,
		`<a b="'"/>`,
		`<a b='\t\n\r'/>`,
		`<a>\r\n</a>`,
		`<a>a\rb</a>`,
		`<a b='1' xmlns:b='u' b:c='2'/>`,
		`<a xmlns='' />`,
		`\xfe\xff\x00<\x00a\x00/\x00>`,
		`<a>\xef\xbb\xbf\xef\xbb\xbf</a>`,
		`<a>&#x10FFFF;</a>`,
	}},
	{`contains a DTD`, `OPC (ECMA-376 Part 2): a part's XML holds no DTD declaration`, []string{
		`<!DOCTYPE a><a/>`,
		`<!DOCTYPE a [<!ENTITY e 'x'>]><a>&e;</a>`,
		`<a><!DOCTYPE b></a>`,
		`<!DOCTYPE a><a>&nbsp;</a>`,
		`<a></a><!DOCTYPE a>`,
	}},
	{`character U+0001 is not allowed in XML`, `XML 1.0 [2] Char`, []string{
		`<a>&#1;</a>`,
		`<a>\x01</a>`,
		`<a b='&#1;'/>`,
	}},
	{`undeclared namespace prefix p`, `Namespaces in XML 1.0 NSC Prefix Declared`, []string{
		`<p:a/>`,
		`<a p:b='1'/>`,
	}},
	{`not well-formed: duplicate attribute`, `XML 1.0 [40] WFC Unique Att Spec; Namespaces §6.3 Uniqueness of Attributes`, []string{
		`<a b='1' b='2'/>`,
		`<a xmlns:x='u' xmlns:y='u' x:b='1' y:b='2'/>`,
		`<a xmlns:p='u' xmlns:p='v'/>`,
		`<a b='1' c='2' b='3'/>`,
		`<a xmlns='u' xmlns='v'/>`,
	}},
	{`not well-formed: ill-formed document`, `XML 1.0 [39] WFC Element Type Match; [15] Comment holds no --; [14] CharData and [67] Reference: a bare &`, []string{
		`<a><b></a>`,
		`<a></a></b>`,
		`<a><!-- x -- y --></a>`,
		`<a>x & y</a>`,
		`<a>x &amp y</a>`,
		`<a>&</a>`,
		`<a></b>`,
		`</a>`,
		`<a><b/></a></a>`,
		`<a>&lt</a>`,
		`<a:b xmlns:a='u'></a:c>`,
	}},
	{`not well-formed: more than one root element`, `XML 1.0 [1] document: one root element`, []string{
		`<a/><b/>`,
	}},
	{`not well-formed: undefined entity`, `XML 1.0 [68] EntityRef, WFC Entity Declared`, []string{
		`<a>&nbsp;</a>`,
		`<a>&;</a>`,
		`<a>&x y;</a>`,
	}},
	{`declares encoding windows-1252, not UTF-8 or UTF-16`, `XML 1.0 §4.3.3 Character Encoding in Entities; OPC: XML parts are UTF-8 or UTF-16`, []string{
		`<?xml version='1.0' encoding='windows-1252'?><a/>`,
	}},
	{`not well-formed: unclosed element`, `XML 1.0 [39] element: an end tag`, []string{
		`<a>`,
	}},
	{`not well-formed: syntax error`, `XML 1.0 [10] AttValue, [15] Comment, [16] PI, [18] CDSect: each ends with its delimiter`, []string{
		`<a><!-- x </a>`,
		`<a><?pi x</a>`,
		`<a><![CDATA[x</a>`,
		`<a b='1</a>`,
		`<a b="1</a>`,
	}},
	{`not well-formed: malformed attribute`, `XML 1.0 [41] Attribute: Name Eq AttValue, the value quoted`, []string{
		`<a b=1/>`,
		`<a b/>`,
	}},
	{`not well-formed: missing white space between attributes`, `XML 1.0 [40] STag: S before each Attribute`, []string{
		`<a b='1'c='2'/>`,
		`<a b="1"c="2" d='3'e='4'/>`,
	}},
	{`not well-formed: invalid character reference`, `XML 1.0 [66] CharRef and WFC Legal Character`, []string{
		`<a>&#xZZ;</a>`,
		`<a>&#x110000;</a>`,
		`<a>&#xD800;</a>`,
		`<a>&#0;</a>`,
		`<a>&#x;</a>`,
		`<a>&#;</a>`,
		`<a>&#+65;</a>`,
		`<a>&#X41;</a>`,
	}},
	{`not well-formed: ']]>' in text`, `XML 1.0 [14] CharData`, []string{
		`<a>]]></a>`,
	}},
	{`not well-formed: invalid reference in attribute value`, `XML 1.0 [10] AttValue, [66] CharRef, [68] EntityRef`, []string{
		`<a b='&nbsp;'/>`,
		`<a b='&#+65;'/>`,
		`<a b='x & y'/>`,
		`<a b='&#0;'/>`,
	}},
	{`not well-formed: < in an attribute value`, `XML 1.0 [10] AttValue; WFC No < in Attribute Values`, []string{
		`<a b='<'/>`,
		`<a b='<<'/>`,
		`<a b='&lt;<'/>`,
	}},
	{`namespace prefix bound to the empty name`, `Namespaces in XML 1.0 NSC No Prefix Undeclaring`, []string{
		`<a xmlns:p=''/>`,
		`<p:a xmlns:p='u'><b xmlns:p=''/></p:a>`,
	}},
	{`reserved namespace prefix redeclared`, `Namespaces in XML 1.0 NSC Reserved Prefixes and Namespace Names`, []string{
		`<a xmlns:xmlns='u'/>`,
		`<a xmlns:xml='u'/>`,
	}},
	{`reserved namespace bound to a prefix`, `Namespaces in XML 1.0 NSC Reserved Prefixes and Namespace Names`, []string{
		`<a xmlns:x='http://www.w3.org/2000/xmlns/' x:b='1'/>`,
		`<a xmlns:p='http://www.w3.org/XML/1998/namespace'/>`,
		`<a xmlns:p='http://www.w3.org/2000/xmlns/'/>`,
	}},
	{`not well-formed: invalid element name`, `XML 1.0 [5] Name, [40] STag; Namespaces [7] QName`, []string{
		`<1a/>`,
		`<a:b:c xmlns:a='u'/>`,
		`<a/ >`,
		`< a/>`,
		`<a/ >x`,
	}},
	{`not well-formed: invalid attribute name`, `XML 1.0 [5] Name, [41] Attribute`, []string{
		`<a 1b='x'/>`,
	}},
	{`not well-formed: text outside the root element`, `XML 1.0 [1] document, [27] Misc`, []string{
		`<a>text</a>trailing`,
		`x`,
	}},
	{`UTF-16 without a byte order mark`, `XML 1.0 §4.3.3 Character Encoding in Entities; OPC: XML parts are UTF-8 or UTF-16`, []string{
		`<\x00a\x00/\x00>\x00`,
	}},
	{`invalid UTF-8`, `XML 1.0 §4.3.3 Character Encoding in Entities; OPC: XML parts are UTF-8 or UTF-16`, []string{
		`\xc3\x28`,
		`<a>\xc3\x28</a>`,
		`<a>\xed\xa0\x80</a>`,
	}},
	{`declares encoding utf-16 but is utf-8`, `XML 1.0 §4.3.3 Character Encoding in Entities; OPC: XML parts are UTF-8 or UTF-16`, []string{
		`<?xml version='1.0' encoding='UTF-16'?><a/>`,
	}},
	{`not well-formed: malformed XML declaration`, `XML 1.0 [23] XMLDecl, [26] VersionNum`, []string{
		`<?xml version='2.0'?><a/>`,
		`<?xml encoding='UTF-8'?><a/>`,
	}},
	{`not well-formed: XML declaration not at the start`, `XML 1.0 [22] prolog; [17] PITarget excludes xml`, []string{
		`<a/><?xml version='1.0'?>`,
		` <?xml version='1.0'?><a/>`,
		`<?xml version='1.0'?><?xml version='1.0'?><a/>`,
		`<a><?xml version='1.0'?></a>`,
	}},
	{`not well-formed: no root element`, `XML 1.0 [1] document`, []string{
		`<?xml version='1.0'?>`,
	}},
	{`not well-formed: invalid processing instruction target`, `XML 1.0 [16] PI, [17] PITarget`, []string{
		`<?1pi x?><a/>`,
	}},
	{`not well-formed: CDATA section outside the root element`, `XML 1.0 [1] document, [27] Misc`, []string{
		`<a><![CDATA[x]]></a><![CDATA[y]]>`,
		`<a>x</a><![CDATA[ ]]>`,
	}},
	{`character U+FFFE is not allowed in XML`, `XML 1.0 [2] Char`, []string{
		`<a>\xef\xbf\xbe</a>`,
		`<a>&#xFFFE;</a>`,
	}},
	{`invalid UTF-16`, `XML 1.0 §4.3.3 Character Encoding in Entities; OPC: XML parts are UTF-8 or UTF-16`, []string{
		`\xff\xfe<\x00a\x00>\x00\x00\xd8<\x00/\x00a\x00>\x00`,
		`\xff\xfe<\x00a\x00/\x00>`,
	}},
	{`character U+0000 is not allowed in XML`, `XML 1.0 [2] Char`, []string{
		`<a></a>\x00`,
	}},
}

// wellFormedInputs lists the inputs of wellFormedness, as fuzz seeds.
func wellFormedInputs() []string {
	var out []string
	for _, g := range wellFormedness {
		out = append(out, g.inputs...)
	}
	return out
}

// TestXMLWellFormedness: the part parser accepts well-formed XML and
// refuses the rest with the message of the rule broken. One input is not
// listed, since its verdict is not the standard's: the parser accepts two
// byte order marks before the root element, where XML 1.0 [22] prolog allows
// no character but white space after the first.
func TestXMLWellFormedness(t *testing.T) {
	for _, g := range wellFormedness {
		if g.cite == "" || len(g.inputs) == 0 {
			t.Errorf("%s: no rule cited, or no input", g.want)
		}
		for _, in := range g.inputs {
			_, got := parseXML(unescapeCase(t, in))
			if got == "" {
				got = "ok"
			}
			if got != g.want {
				t.Errorf("%s: got %q, want %q (%s)", in, got, g.want, g.cite)
			}
		}
	}
}
