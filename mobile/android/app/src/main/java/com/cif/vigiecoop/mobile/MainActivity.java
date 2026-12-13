package com.cif.vigiecoop.mobile;

import android.os.Bundle;

import com.getcapacitor.BridgeActivity;

public class MainActivity extends BridgeActivity {

    @Override
    public void onCreate(Bundle savedInstanceState) {
        // Les plugins propres à l'application se déclarent avant super.onCreate.
        registerPlugin(ImpressionPlugin.class);
        registerPlugin(CoffrePlugin.class);
        super.onCreate(savedInstanceState);
    }
}
