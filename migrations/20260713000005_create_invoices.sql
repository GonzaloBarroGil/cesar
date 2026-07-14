-- ============================================================================
-- Invoices module: invoices, invoice_lines, notas, recibos
-- Depends on: consorcios (20260622000002), periodos (20260713000003)
-- ============================================================================

-- Enums
CREATE TYPE invoice_type AS ENUM ('001', '006', '011', '051');
CREATE TYPE invoice_status AS ENUM ('ACTIVA', 'ANULADA');
CREATE TYPE iva_rate AS ENUM ('21', '10_5', '27', '0', 'EXENTO');
CREATE TYPE nota_type AS ENUM ('CREDITO', 'DEBITO');
CREATE TYPE nota_status AS ENUM ('ACTIVA', 'ANULADA');
CREATE TYPE adjustment_reason AS ENUM (
    'RETURN',
    'DISCOUNT',
    'CANCELLATION',
    'ERROR',
    'POST_BILLING_DISCOUNT',
    'ADDITIONAL_CHARGE',
    'PRICE_ADJUSTMENT',
    'INTEREST',
    'OTHER'
);
CREATE TYPE recibo_type AS ENUM ('009', '015');
CREATE TYPE recibo_status AS ENUM ('ACTIVO', 'ANULADO');

-- ─── Invoices ────────────────────────────────────────────────────────────────

CREATE TABLE invoices (
    id UUID NOT NULL,
    version INTEGER NOT NULL,
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    tipo_comprobante invoice_type NOT NULL,
    punto_venta INTEGER NOT NULL CHECK (punto_venta >= 1 AND punto_venta <= 9999),
    numero_comprobante INTEGER NOT NULL CHECK (numero_comprobante >= 1),
    cae VARCHAR(20) NOT NULL,
    cae_vencimiento DATE NOT NULL,
    fecha_emision DATE NOT NULL,
    fecha_vencimiento DATE,

    -- Emisor
    emisor_cuit VARCHAR(11) NOT NULL,
    emisor_razon_social VARCHAR(255) NOT NULL,
    emisor_domicilio VARCHAR(300) NOT NULL,
    emisor_condicion_iva VARCHAR(20) NOT NULL CHECK (
        emisor_condicion_iva IN ('RI', 'EXENTO', 'MONOTRIBUTISTA', 'CF', 'NO_RESPONSABLE')
    ),
    emisor_iibb VARCHAR(30),
    emisor_inicio_actividades DATE NOT NULL,

    -- Receptor
    receptor_cuit VARCHAR(11),
    receptor_razon_social VARCHAR(255),
    receptor_domicilio VARCHAR(300),
    receptor_condicion_iva VARCHAR(20) NOT NULL CHECK (
        receptor_condicion_iva IN ('RI', 'EXENTO', 'MONOTRIBUTISTA', 'CF', 'NO_RESPONSABLE')
    ),

    -- IVA breakdown (all in cents)
    neto_gravado_21_cents BIGINT NOT NULL DEFAULT 0,
    iva_21_cents BIGINT NOT NULL DEFAULT 0,
    neto_gravado_105_cents BIGINT NOT NULL DEFAULT 0,
    iva_105_cents BIGINT NOT NULL DEFAULT 0,
    neto_gravado_27_cents BIGINT NOT NULL DEFAULT 0,
    iva_27_cents BIGINT NOT NULL DEFAULT 0,
    neto_exento_cents BIGINT NOT NULL DEFAULT 0,
    neto_no_gravado_cents BIGINT NOT NULL DEFAULT 0,

    -- Other taxes
    otros_impuestos JSONB NOT NULL DEFAULT '[]',

    -- Totals
    importe_total_cents BIGINT NOT NULL CHECK (importe_total_cents >= 0),
    iva_contenido_cents BIGINT NOT NULL DEFAULT 0,

    -- ARCA data
    qr_code TEXT NOT NULL DEFAULT '',
    adicionales_rg JSONB NOT NULL DEFAULT '{}',
    leyenda TEXT,

    -- Audit (P3 immutable)
    status invoice_status NOT NULL DEFAULT 'ACTIVA',
    hash VARCHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_by UUID NOT NULL,
    tombstone BOOLEAN NOT NULL DEFAULT FALSE,

    PRIMARY KEY (id, version),
    UNIQUE (tipo_comprobante, punto_venta, numero_comprobante)
);

CREATE INDEX idx_invoices_consorcio ON invoices(consorcio_id);
CREATE INDEX idx_invoices_cae ON invoices(cae);
CREATE INDEX idx_invoices_tipo_pv_numero ON invoices(tipo_comprobante, punto_venta, numero_comprobante);
CREATE INDEX idx_invoices_status ON invoices(status) WHERE tombstone = FALSE;
CREATE INDEX idx_invoices_emision ON invoices(consorcio_id, fecha_emision);

-- ─── Invoice Lines ───────────────────────────────────────────────────────────

CREATE TABLE invoice_lines (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    invoice_id UUID NOT NULL,
    orden SMALLINT NOT NULL,
    descripcion TEXT NOT NULL,
    cantidad DECIMAL(10,4) NOT NULL CHECK (cantidad >= 0),
    unidad_medida VARCHAR(20) NOT NULL DEFAULT 'unidad',
    precio_unitario_cents BIGINT NOT NULL CHECK (precio_unitario_cents >= 0),
    subtotal_cents BIGINT NOT NULL CHECK (subtotal_cents >= 0),
    alicuota_iva iva_rate NOT NULL,
    importe_iva_cents BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (invoice_id, orden)
);

CREATE INDEX idx_invoice_lines_invoice ON invoice_lines(invoice_id);

-- ─── Notas de Crédito / Débito ───────────────────────────────────────────────

CREATE TABLE notas_credito_debito (
    id UUID NOT NULL,
    version INTEGER NOT NULL,
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    nota_type nota_type NOT NULL,
    invoice_id UUID NOT NULL,          -- the underlying invoice data lives in invoices table
    comprobante_asociado_tipo invoice_type NOT NULL,
    comprobante_asociado_pv INTEGER NOT NULL,
    comprobante_asociado_numero INTEGER NOT NULL,
    motivo adjustment_reason NOT NULL,
    status nota_status NOT NULL DEFAULT 'ACTIVA',
    hash VARCHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_by UUID NOT NULL,
    tombstone BOOLEAN NOT NULL DEFAULT FALSE,

    PRIMARY KEY (id, version)
);

CREATE INDEX idx_notas_consorcio ON notas_credito_debito(consorcio_id);
CREATE INDEX idx_notas_invoice ON notas_credito_debito(invoice_id);
CREATE INDEX idx_notas_asociado ON notas_credito_debito(
    comprobante_asociado_tipo,
    comprobante_asociado_pv,
    comprobante_asociado_numero
);

-- ─── Recibos ─────────────────────────────────────────────────────────────────

CREATE TABLE recibos (
    id UUID NOT NULL,
    version INTEGER NOT NULL,
    consorcio_id UUID NOT NULL REFERENCES consorcios(id),
    tipo_comprobante recibo_type NOT NULL,
    punto_venta INTEGER NOT NULL CHECK (punto_venta >= 1 AND punto_venta <= 9999),
    numero_comprobante INTEGER NOT NULL CHECK (numero_comprobante >= 1),
    fecha_emision DATE NOT NULL,
    fecha_pago DATE NOT NULL,
    importe_pagado_cents BIGINT NOT NULL CHECK (importe_pagado_cents > 0),
    medio_pago VARCHAR(100) NOT NULL,
    factura_asociada_id UUID,
    liquidacion_ref UUID,
    status recibo_status NOT NULL DEFAULT 'ACTIVO',
    hash VARCHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    tombstone BOOLEAN NOT NULL DEFAULT FALSE,

    PRIMARY KEY (id, version),
    UNIQUE (tipo_comprobante, punto_venta, numero_comprobante)
);

CREATE INDEX idx_recibos_consorcio ON recibos(consorcio_id);
CREATE INDEX idx_recibos_factura ON recibos(factura_asociada_id) WHERE factura_asociada_id IS NOT NULL;
CREATE INDEX idx_recibos_liquidacion ON recibos(liquidacion_ref) WHERE liquidacion_ref IS NOT NULL;
CREATE INDEX idx_recibos_emision ON recibos(consorcio_id, fecha_emision);
