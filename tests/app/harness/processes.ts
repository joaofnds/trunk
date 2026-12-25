export function descendantsOf(table: string, root: number): string[] {
	const rows = table.split("\n").flatMap((line) => {
		const [pid, ppid] = line.trim().split(/\s+/, 2).map(Number);
		return Number.isInteger(pid) && Number.isInteger(ppid)
			? [{ pid, ppid, line: line.trim() }]
			: [];
	});

	const found: string[] = [];
	let parents = new Set([root]);
	while (parents.size > 0) {
		const children = rows.filter((row) => parents.has(row.ppid));
		found.push(...children.map((row) => row.line));
		parents = new Set(children.map((row) => row.pid));
	}
	return found;
}

export function isRunning(pid: number): boolean {
	try {
		process.kill(pid, 0);
		return true;
	} catch {
		return false;
	}
}
