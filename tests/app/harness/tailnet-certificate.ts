import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import tls from "node:tls";

const ROOT_EXTENSIONS = `basicConstraints=critical,CA:TRUE
keyUsage=critical,keyCertSign
`;

/**
 * A root made for one tailnet alone, written to `root.pem` in `directory`, and
 * the certificate it signs for every machine name under `suffix`, as Serve holds
 * one for its own.
 */
export function certified(
	directory: string,
	suffix: string,
): tls.SecureContext {
	const files = new CertificateFiles(directory);
	files.request("root", "Tailnet stand-in root", ROOT_EXTENSIONS);
	files.sign("root", ["-signkey", files.at("root.key")]);
	files.request("leaf", `*.${suffix}`, leafExtensions(suffix));
	files.sign("leaf", [
		"-CA",
		files.at("root.pem"),
		"-CAkey",
		files.at("root.key"),
		"-set_serial",
		"2",
	]);

	return tls.createSecureContext({
		key: readFileSync(files.at("leaf.key")),
		cert: readFileSync(files.at("leaf.pem")),
	});
}

function leafExtensions(suffix: string): string {
	return `subjectAltName=DNS:*.${suffix}
extendedKeyUsage=serverAuth
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature
`;
}

/** The files `openssl` reads and writes to make a certificate, each named after
 *  the certificate it belongs to. */
class CertificateFiles {
	constructor(private readonly directory: string) {}

	at(name: string): string {
		return join(this.directory, name);
	}

	/** Writes a new key for `name`, the extensions its certificate is to carry, and
	 *  the request for that certificate. */
	request(name: string, commonName: string, extensions: string): void {
		writeFileSync(this.at(`${name}.ext`), extensions);
		openssl([
			"ecparam",
			"-name",
			"prime256v1",
			"-genkey",
			"-noout",
			"-out",
			this.at(`${name}.key`),
		]);
		openssl([
			"req",
			"-new",
			"-key",
			this.at(`${name}.key`),
			"-subj",
			`/CN=${commonName}`,
			"-out",
			this.at(`${name}.csr`),
		]);
	}

	/** Writes the certificate `name` asked for, signed by what `signer` names. The
	 *  digest is named because macOS rejects the weaker one some versions of
	 *  LibreSSL choose. */
	sign(name: string, signer: readonly string[]): void {
		openssl([
			"x509",
			"-req",
			"-in",
			this.at(`${name}.csr`),
			...signer,
			"-sha256",
			"-days",
			"1",
			"-extfile",
			this.at(`${name}.ext`),
			"-out",
			this.at(`${name}.pem`),
		]);
	}
}

function openssl(args: readonly string[]): void {
	execFileSync("openssl", args, { stdio: ["ignore", "ignore", "pipe"] });
}
