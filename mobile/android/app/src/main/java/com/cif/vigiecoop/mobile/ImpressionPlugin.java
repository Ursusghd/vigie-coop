package com.cif.vigiecoop.mobile;

import android.content.Context;
import android.print.PrintAttributes;
import android.print.PrintManager;
import android.webkit.WebView;

import com.getcapacitor.Plugin;
import com.getcapacitor.PluginCall;
import com.getcapacitor.PluginMethod;
import com.getcapacitor.annotation.CapacitorPlugin;

/**
 * Export PDF de la fiche d'analyse et de la déclaration CENTIF.
 *
 * Dans un navigateur, l'application appelle window.print() ; dans la WebView
 * d'une application Android, cet appel ne fait rien. Ce plugin ouvre donc la
 * boîte de dialogue d'impression du système sur le contenu de la WebView :
 * elle applique la feuille de style « @media print » de l'application et
 * propose « Enregistrer au format PDF », comme dans Chrome.
 *
 * Rien n'est écrit ni transmis par ce plugin : c'est l'agent qui choisit la
 * destination dans la boîte de dialogue.
 */
@CapacitorPlugin(name = "Impression")
public class ImpressionPlugin extends Plugin {

    @PluginMethod
    public void imprimer(PluginCall call) {
        final String titre = call.getString("titre", "VIGIE-Coop");
        getActivity().runOnUiThread(() -> {
            try {
                // Le service d'impression exige le contexte de l'activité.
                PrintManager gestionnaire =
                    (PrintManager) getActivity().getSystemService(Context.PRINT_SERVICE);
                WebView vue = getBridge().getWebView();
                gestionnaire.print(
                    titre,
                    vue.createPrintDocumentAdapter(titre),
                    new PrintAttributes.Builder().build()
                );
                call.resolve();
            } catch (Exception e) {
                call.reject("Impression indisponible sur cet appareil", e);
            }
        });
    }
}
