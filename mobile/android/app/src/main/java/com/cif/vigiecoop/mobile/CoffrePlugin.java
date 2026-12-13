package com.cif.vigiecoop.mobile;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;

import com.getcapacitor.JSObject;
import com.getcapacitor.Plugin;
import com.getcapacitor.PluginCall;
import com.getcapacitor.PluginMethod;
import com.getcapacitor.annotation.CapacitorPlugin;

import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.KeyStore;

import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * Coffre des secrets du téléphone (jeton d'appairage du poste).
 *
 * Chaque valeur est chiffrée en AES-256-GCM avec une clé tenue par le
 * Keystore Android : la clé ne quitte jamais le matériel sécurisé du
 * téléphone, et une copie des données de l'application (sauvegarde, outil
 * de débogage) ne contient que du texte chiffré inutilisable ailleurs.
 */
@CapacitorPlugin(name = "Coffre")
public class CoffrePlugin extends Plugin {

    private static final String ALIAS = "vigie-coop-coffre";
    private static final String FICHIER = "vigie_coffre";

    private SharedPreferences preferences() {
        return getContext().getSharedPreferences(FICHIER, Context.MODE_PRIVATE);
    }

    private SecretKey cle() throws Exception {
        KeyStore magasin = KeyStore.getInstance("AndroidKeyStore");
        magasin.load(null);
        if (magasin.containsAlias(ALIAS)) {
            return ((KeyStore.SecretKeyEntry) magasin.getEntry(ALIAS, null)).getSecretKey();
        }
        KeyGenerator generateur = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        generateur.init(new KeyGenParameterSpec.Builder(ALIAS,
                KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build());
        return generateur.generateKey();
    }

    @PluginMethod
    public void ecrire(PluginCall call) {
        String nom = call.getString("cle");
        String valeur = call.getString("valeur", "");
        if (nom == null) {
            call.reject("Clé manquante");
            return;
        }
        try {
            Cipher chiffre = Cipher.getInstance("AES/GCM/NoPadding");
            chiffre.init(Cipher.ENCRYPT_MODE, cle());
            byte[] iv = chiffre.getIV();
            byte[] texte = chiffre.doFinal(valeur.getBytes(StandardCharsets.UTF_8));
            ByteBuffer tampon = ByteBuffer.allocate(1 + iv.length + texte.length);
            tampon.put((byte) iv.length).put(iv).put(texte);
            preferences().edit().putString(nom, Base64.encodeToString(tampon.array(), Base64.NO_WRAP)).apply();
            call.resolve();
        } catch (Exception erreur) {
            call.reject("Coffre indisponible : " + erreur.getMessage());
        }
    }

    @PluginMethod
    public void lire(PluginCall call) {
        String nom = call.getString("cle");
        JSObject reponse = new JSObject();
        String stocke = nom == null ? null : preferences().getString(nom, null);
        if (stocke == null) {
            reponse.put("valeur", (String) null);
            call.resolve(reponse);
            return;
        }
        try {
            ByteBuffer tampon = ByteBuffer.wrap(Base64.decode(stocke, Base64.NO_WRAP));
            byte[] iv = new byte[tampon.get()];
            tampon.get(iv);
            byte[] texte = new byte[tampon.remaining()];
            tampon.get(texte);
            Cipher chiffre = Cipher.getInstance("AES/GCM/NoPadding");
            chiffre.init(Cipher.DECRYPT_MODE, cle(), new GCMParameterSpec(128, iv));
            reponse.put("valeur", new String(chiffre.doFinal(texte), StandardCharsets.UTF_8));
            call.resolve(reponse);
        } catch (Exception erreur) {
            call.reject("Coffre illisible : " + erreur.getMessage());
        }
    }

    @PluginMethod
    public void effacer(PluginCall call) {
        String nom = call.getString("cle");
        if (nom != null) {
            preferences().edit().remove(nom).apply();
        }
        call.resolve();
    }
}
