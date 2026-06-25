CREATE TABLE consorcios (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    cuit VARCHAR(11) NOT NULL UNIQUE,
    razon_social VARCHAR(200) NOT NULL,
    domicilio VARCHAR(300) NOT NULL,
    admin_matricula VARCHAR(50),
    fiscal_year_start SMALLINT NOT NULL DEFAULT 1 CHECK (fiscal_year_start BETWEEN 1 AND 12),
    late_interest_rate DECIMAL(5,2) NOT NULL DEFAULT 3.00,
    round_off_limit DECIMAL(5,2) NOT NULL DEFAULT 0.50,
    status VARCHAR(20) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'INACTIVE')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_consorcios_cuit ON consorcios(cuit);
