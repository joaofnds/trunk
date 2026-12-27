/** `accepting` names the one baseline a run may rewrite, or is `all`. */
export function isAccepted(
	baseline: string,
	{ accepting }: { readonly accepting: string | undefined },
): boolean {
	return accepting === "all" || accepting === baseline;
}
