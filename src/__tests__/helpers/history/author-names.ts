export function authorNames(count: number): string[] {
	return Array.from({ length: count }, (_, index) => `Author ${index}`);
}
