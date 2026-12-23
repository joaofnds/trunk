/** A commit's id cut to the length the window shows one at. */
export function shortOid(oid: string): string {
	return oid.slice(0, 7);
}
