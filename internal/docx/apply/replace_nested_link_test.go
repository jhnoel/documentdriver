package apply

import "testing"

// TestReplaceInWrapperInLink: new linked text beside content kept in a
// wrapper inside its link goes there without a second hyperlink around
// it, and text that is not linked goes before the link, or after it.
func TestReplaceInWrapperInLink(t *testing.T) {
	const open, end = `<w:hyperlink w:anchor="B"><w:smartTag w:element="e">`, `</w:smartTag></w:hyperlink>`
	content := open + keptRun("aa ") + symbolRun + keptRun("bb ") + symbolRun + end
	readsAsSent(t, "text in the link", content,
		`<a href="#B">xx `+symbolRef("1")+`yy `+symbolRef("2")+`</a>`)
	readsAsSent(t, "text before the link", `<w:smartTag w:element="f">`+symbolRun+keptRun("cc ")+content+`</w:smartTag>`,
		symbolRef("1")+`zz <a href="#B">xx `+symbolRef("2")+`yy `+symbolRef("3")+`</a>`)
	const link = `<w:hyperlink w:anchor="B">`
	readsAsSent(t, "text between two links", `<w:smartTag w:element="f">`+link+symbolRun+keptRun("old ")+`</w:hyperlink>`+keptRun("mid ")+
		link+keptRun("be ")+symbolRun+`</w:hyperlink></w:smartTag>`,
		`<a href="#B">`+symbolRef("1")+`new </a>then <a href="#B">do `+symbolRef("2")+`</a>`)
}
