export function forget(work: () => Promise<void>, done: () => void) {
	work().catch(() => {});
	work().catch((_error) => {});
	work().then(done, () => {});
	try {
		done();
	} catch {}
	try {
		done();
	} catch (_error) {}
	try {
		done();
	} catch {
	} finally {
		done();
	}
	try {
		done();
	} catch (_error) {
	} finally {
		done();
	}
}
