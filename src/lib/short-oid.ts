const SHORT_LENGTH = 7;

export function shortOid(oid: string): string {
	return oid.slice(0, SHORT_LENGTH);
}
