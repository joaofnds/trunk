export const SYNTAX = [
	"keyword",
	"string",
	"comment",
	"number",
	"type",
	"function",
	"variable",
	"punctuation",
	"regexp",
	"escape",
	"attribute",
	"property",
] as const;

export const FILE_STATUSES = [
	"new",
	"modified",
	"deleted",
	"renamed",
	"typechange",
	"conflicted",
] as const;

export const THREAD_STATES = [
	"open",
	"addressed",
	"done",
	"dismissed",
	"stale",
] as const;
