import java.io.*;
import org.apache.pdfbox.Loader;
import org.apache.pdfbox.pdmodel.*;
import org.apache.pdfbox.pdmodel.encryption.*;
import com.itextpdf.text.*;
import com.itextpdf.text.pdf.*;

public class GenerarConJava {
    static final String TEXTO = "PinDesk secreto 42";
    public static void main(String[] a) throws Exception {
        String out = a[0];
        byte[] base = java.nio.file.Files.readAllBytes(new File(a[1]).toPath());
        // PDFBox: 40, 128 RC4, 128 AES, 256 AES (R6)
        Object[][] pb = {{40, false, "rc4-40"}, {128, false, "rc4-128"}, {128, true, "aes-128"}, {256, true, "aes-256-r6"}};
        for (Object[] c : pb) {
            try (PDDocument d = Loader.loadPDF(base)) {
                StandardProtectionPolicy sp = new StandardProtectionPolicy("duenyo", "clave", new AccessPermission());
                sp.setEncryptionKeyLength((Integer) c[0]);
                sp.setPreferAES((Boolean) c[1]);
                d.protect(sp);
                d.save(new File(out, "pdfbox-" + c[2] + ".pdf"));
            }
        }
        // PDFBox con contraseña de usuario vacía
        try (PDDocument d = Loader.loadPDF(base)) {
            AccessPermission ap = new AccessPermission(); ap.setCanPrint(false); ap.setCanExtractContent(false);
            StandardProtectionPolicy sp = new StandardProtectionPolicy("duenyo", "", ap);
            sp.setEncryptionKeyLength(256); d.protect(sp);
            d.save(new File(out, "pdfbox-aes-256-r6-solo-propietario.pdf"));
        }
        // PDFBox unicode R6
        try (PDDocument d = Loader.loadPDF(base)) {
            StandardProtectionPolicy sp = new StandardProtectionPolicy("duenyo", "contraseña€", new AccessPermission());
            sp.setEncryptionKeyLength(256); d.protect(sp);
            d.save(new File(out, "pdfbox-aes-256-r6-unicode.pdf"));
        }
        // iText 5: RC4 40/128, AES 128/256, con y sin metadatos, con índice comprimido (full compression)
        Object[][] it = {
            {PdfWriter.STANDARD_ENCRYPTION_40, "rc4-40", false},
            {PdfWriter.STANDARD_ENCRYPTION_128, "rc4-128", false},
            {PdfWriter.STANDARD_ENCRYPTION_128 | PdfWriter.DO_NOT_ENCRYPT_METADATA, "rc4-128-sin-metadatos", false},
            {PdfWriter.ENCRYPTION_AES_128, "aes-128", false},
            {PdfWriter.ENCRYPTION_AES_128 | PdfWriter.DO_NOT_ENCRYPT_METADATA, "aes-128-sin-metadatos", false},
            {PdfWriter.ENCRYPTION_AES_256, "aes-256", false},
            {PdfWriter.ENCRYPTION_AES_128, "aes-128-comprimido", true},
            {PdfWriter.ENCRYPTION_AES_256, "aes-256-comprimido", true},
        };
        for (Object[] c : it) {
            Document doc = new Document(new com.itextpdf.text.Rectangle(300, 200));
            PdfWriter w = PdfWriter.getInstance(doc, new FileOutputStream(new File(out, "itext5-" + c[1] + ".pdf")));
            if ((Boolean) c[2]) w.setFullCompression();
            w.setEncryption("clave".getBytes("ISO-8859-1"), "duenyo".getBytes("ISO-8859-1"), PdfWriter.ALLOW_PRINTING, (Integer) c[0]);
            w.createXmpMetadata();
            doc.addTitle("Prueba con clave");
            doc.open();
            doc.add(new Paragraph(TEXTO));
            doc.close();
        }
        // iText 5 (stamper) sobre el de reportlab, añadiendo en modo incremental (append) a un cifrado
        {
            PdfReader r = new PdfReader(new File(out, "itext5-aes-128.pdf").getPath(), "duenyo".getBytes());
            PdfStamper s = new PdfStamper(r, new FileOutputStream(new File(out, "itext5-aes-128-incremental.pdf")), '\0', true);
            PdfContentByte cb = s.getOverContent(1);
            cb.beginText(); cb.setFontAndSize(BaseFont.createFont(), 10); cb.setTextMatrix(20, 20); cb.showText("añadido despues"); cb.endText();
            s.close(); r.close();
        }
    }
}
