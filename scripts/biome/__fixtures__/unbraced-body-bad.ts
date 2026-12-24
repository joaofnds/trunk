export function bodies(names: string[], log: (text: string) => void): void {
	if (names.length > 2)
		log("a body on the next line, too long to sit beside its condition");

	if (
		names.includes("a name long enough to break the condition") &&
		names.includes("across several lines")
	)
		log("a condition over several lines");

	if (names.length > 2) {
		log("braces first");
	} else log("then none");

	if (names.length > 2) log("no braces first");
	else {
		log("then braces");
	}

	if (names.length > 2) {
		log("braces first");
	} else if (names.length > 1) log("then none");

	for (const name of names)
		log(`${name} and more text than fits beside the head of the loop`);

	for (let at = 0; at < names.length; at++)
		log(`${names[at]} and more text than fits beside the head`);

	for (const at in names)
		log(`${at} and more text than fits beside the head of the loop`);

	while (names.length > 2)
		log(`${names.pop()} and more text than fits beside the head`);
}
