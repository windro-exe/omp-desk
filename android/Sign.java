import java.io.FileInputStream;
import java.math.BigInteger;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyStore;
import java.security.PrivateKey;
import java.security.Signature;
import java.security.interfaces.RSAPublicKey;
import java.util.Base64;

/** java Sign.java <key file> <text file>: prints the signature. With a third name it writes the public half there, as Windows reads it. */
class Sign {
	public static void main(String[] a) throws Exception {
		KeyStore store = KeyStore.getInstance("PKCS12");
		store.load(new FileInputStream(a[0]), "android".toCharArray());
		Signature s = Signature.getInstance("SHA256withRSA");
		s.initSign((PrivateKey) store.getKey("omp", "android".toCharArray()));
		s.update(Files.readAllBytes(Path.of(a[1])));
		System.out.print(Base64.getEncoder().encodeToString(s.sign()));
		if (a.length < 3) return;
		RSAPublicKey k = (RSAPublicKey) store.getCertificate("omp").getPublicKey();
		byte[] e = plain(k.getPublicExponent()), n = plain(k.getModulus());
		ByteBuffer b = ByteBuffer.allocate(24 + e.length + n.length).order(ByteOrder.LITTLE_ENDIAN);
		b.putInt(0x31415352).putInt(n.length * 8).putInt(e.length).putInt(n.length).putInt(0).putInt(0).put(e).put(n);
		Files.write(Path.of(a[2]), b.array());
	}

	private static byte[] plain(BigInteger x) {
		byte[] b = x.toByteArray();
		return b[0] == 0 ? java.util.Arrays.copyOfRange(b, 1, b.length) : b;
	}
}
