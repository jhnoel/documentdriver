package ops

// Ops is the operation table: the 43 operations of the agent contract
// (docs/contract.md, section 3), in its order. Each entry is defined in
// its own file, run_<name>.go, with the operation's Spec and Run, so that
// a change to an operation touches that file only.
var Ops = []OpDef{
	opTextReplace,
	opTextRevise,
	opTextInsert,
	opTextFormat,
	opParagraphInsert,
	opParagraphReplace,
	opParagraphDelete,
	opParagraphFormat,
	opListSet,
	opEquationReplace,
	opEquationDelete,
	opTableInsert,
	opTableDelete,
	opTableFormat,
	opRowInsert,
	opRowDelete,
	opRowFormat,
	opColumnInsert,
	opColumnDelete,
	opCellMerge,
	opCellSplit,
	opCellFormat,
	opSectionSetMargins,
	opSectionSetLayout,
	opSectionSetBoundary,
	opSectionSetFirstPage,
	opDocumentSetEvenOddHeaders,
	opDocumentSetProperties,
	opHeaderSet,
	opHeaderDelete,
	opFooterSet,
	opFooterDelete,
	opCommentAdd,
	opCommentReply,
	opCommentSetStatus,
	opCommentDelete,
	opBookmarkAdd,
	opBookmarkRename,
	opBookmarkMove,
	opBookmarkDelete,
	opRevisionAccept,
	opRevisionReject,
	opRevisionConvertToFormatting,
}

// Description is the operation's description.
func (d *OpDef) Description() string { return opDocs[d.Name] }
