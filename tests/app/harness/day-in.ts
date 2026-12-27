/** The day a moment falls on in a zone, as `YYYY-MM-DD`. */
export function dayIn(timeZone: string, seconds: number): string {
	return new Intl.DateTimeFormat("en-CA", {
		timeZone,
		year: "numeric",
		month: "2-digit",
		day: "2-digit",
	}).format(new Date(seconds * 1_000));
}
