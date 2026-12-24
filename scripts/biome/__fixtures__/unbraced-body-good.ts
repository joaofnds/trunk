export function bodies(names: string[], log: (text: string) => void): void {
	if (names.length === 0) return;

	if (names.length > 3) log("one line");
	else if (names.length > 2) log("one line");

	if (names.length > 2) {
		log("braces");
	} else if (names.length > 1) {
		log("braces");
	} else {
		log("braces");
	}

	if (names.length > 2 && names.length < 9) {
		log("braces");
	}

	for (const name of names) log(name);
	while (names.length > 2) names.pop();
	if (names.length > 4) log("one line");
	else log("one line");

	for (const name of names) {
		if (name === "") continue;

		log(name);
	}
}
