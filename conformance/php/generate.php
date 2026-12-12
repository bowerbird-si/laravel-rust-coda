<?php

// Runs every case in ../cases/*.json through codelicious/php-coda-parser and writes
// ../fixtures/<group>.json with a provenance header.

declare(strict_types=1);

require __DIR__ . '/vendor/autoload.php';

use Codelicious\Coda\Lines\EndSummaryLine;
use Codelicious\Coda\Lines\IdentificationLine;
use Codelicious\Coda\Lines\InformationPart1Line;
use Codelicious\Coda\Lines\InformationPart2Line;
use Codelicious\Coda\Lines\InformationPart3Line;
use Codelicious\Coda\Lines\InitialStateLine;
use Codelicious\Coda\Lines\LineInterface;
use Codelicious\Coda\Lines\MessageLine;
use Codelicious\Coda\Lines\NewStateLine;
use Codelicious\Coda\Lines\TransactionPart1Line;
use Codelicious\Coda\Lines\TransactionPart2Line;
use Codelicious\Coda\Lines\TransactionPart3Line;
use Codelicious\Coda\LinesParser;
use Codelicious\Coda\Parser;
use Codelicious\Coda\Statements\Statement;
use Codelicious\Coda\Statements\Transaction;

$casesDir = dirname(__DIR__) . '/cases';
$outDir = dirname(__DIR__) . '/fixtures';
@mkdir($outDir, 0o755, true);

$installed = json_decode((string) file_get_contents(__DIR__ . '/vendor/composer/installed.json'), true);
$versions = [];
foreach ($installed['packages'] ?? $installed as $package) {
    $versions[$package['name']] = $package['version'];
}
ksort($versions);

$caseFiles = glob($casesDir . '/*.json') ?: [];
sort($caseFiles);

foreach ($caseFiles as $file) {
    $group = basename($file, '.json');
    $cases = json_decode((string) file_get_contents($file), true, flags: JSON_THROW_ON_ERROR);
    $out = [];
    foreach ($cases['cases'] as $case) {
        $out[] = ['id' => $case['id'], 'out' => dispatch($case, $casesDir)];
    }
    $fixture = [
        'generated_by' => [
            'generator' => 'conformance/php/generate.php',
            'php' => PHP_VERSION,
            'packages' => $versions,
        ],
        'group' => $group,
        'cases' => $out,
    ];
    file_put_contents(
        "$outDir/$group.json",
        json_encode($fixture, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE) . "\n"
    );
}

/**
 * @param array<string, mixed> $case
 * @return array<string, mixed>
 */
function dispatch(array $case, string $casesDir): array
{
    try {
        return match ($case['fn']) {
            'parse_file' => [
                'ok' => true,
                'statements' => array_map(
                    'serializeStatement',
                    (new Parser())->parseFile($casesDir . '/' . $case['file'])
                ),
            ],
            'parse_lines' => [
                'ok' => true,
                'statements' => array_map(
                    'serializeStatement',
                    (new Parser())->parse($case['lines'])
                ),
            ],
            'raw_parse_file' => [
                'ok' => true,
                'lines' => array_map(
                    'serializeLine',
                    (new LinesParser())->parseFile($casesDir . '/' . $case['file'])
                ),
            ],
            'raw_parse_lines' => [
                'ok' => true,
                'lines' => array_map(
                    'serializeLine',
                    (new LinesParser())->parse($case['lines'])
                ),
            ],
            default => throw new InvalidArgumentException("unknown fn {$case['fn']}"),
        };
    } catch (\Throwable $e) {
        return [
            'ok' => false,
            'error_class' => get_class($e),
            'error_message' => $e->getMessage(),
        ];
    }
}

/** @return array<string, mixed> */
function serializeStatement(Statement $s): array
{
    $acc = $s->getAccount();
    return [
        'date' => $s->getDate()->format('Y-m-d'),
        'new_date' => $s->getNewDate()->format('Y-m-d'),
        'sequence_number' => $s->getSequenceNumber(),
        'initial_balance' => $s->getInitialBalance(),
        'new_balance' => $s->getNewBalance(),
        'informational_message' => $s->getInformationalMessage(),
        'account' => [
            'name' => $acc->getName(),
            'bic' => $acc->getBic(),
            'company_identification_number' => $acc->getCompanyIdentificationNumber(),
            'number' => $acc->getNumber(),
            'currency_code' => $acc->getCurrencyCode(),
            'country_code' => $acc->getCountryCode(),
            'description' => $acc->getDescription(),
        ],
        'transactions' => array_map('serializeTransaction', $s->getTransactions()),
    ];
}

/** @return array<string, mixed> */
function serializeTransaction(Transaction $t): array
{
    $other = $t->getAccount();
    $code = $t->getTransactionCode();
    $sdd = $t->getSepaDirectDebit();

    return [
        'account' => [
            'name' => $other->getName(),
            'bic' => $other->getBic(),
            'number' => $other->getNumber(),
            'currency_code' => $other->getCurrencyCode(),
        ],
        'statement_sequence' => $t->getStatementSequence(),
        'transaction_sequence' => $t->getTransactionSequence(),
        'transaction_sequence_detail' => $t->getTransactionSequenceDetail(),
        'transaction_date' => $t->getTransactionDate()->format('Y-m-d'),
        'valuta_date' => $t->getValutaDate()->format('Y-m-d'),
        'amount' => $t->getAmount(),
        'message' => $t->getMessage(),
        'structured_message' => $t->getStructuredMessage(),
        'client_reference' => $t->getClientReference(),
        'transaction_code' => [
            'type' => $code->getType(),
            'family' => $code->getFamily(),
            'operation' => $code->getOperation(),
            'category' => $code->getCategory(),
        ],
        'sepa_direct_debit' => $sdd === null ? null : [
            'settlement_date' => $sdd->getSettlementDate()->getValue()->format('Y-m-d'),
            'type' => $sdd->getType(),
            'scheme' => $sdd->getScheme(),
            'paid_reason' => $sdd->getPaidReason(),
            'creditor_identification_code' => $sdd->getCreditorIdentificationCode(),
            'mandate_reference' => $sdd->getMandateReference(),
        ],
    ];
}

/** @return array<string, mixed> */
function serializeLine(LineInterface $line): array
{
    $base = ['type' => $line->getType()->getValue()];

    if ($line instanceof IdentificationLine) {
        return $base + [
            'creation_date' => $line->getCreationDate()->getValue()->format('Y-m-d'),
            'bank_id' => $line->getBankIdentificationNumber()->getValue(),
            'is_duplicate' => $line->isDuplicate(),
            'application_code' => $line->getApplicationCode()->getValue(),
            'file_reference' => $line->getFileReference()->getValue(),
            'account_name' => $line->getAccountName()->getValue(),
            'account_bic' => $line->getAccountBic()->getValue(),
            'company_id' => $line->getAccountCompanyIdentificationNumber()->getValue(),
            'external_app_code' => $line->getExternalApplicationCode()->getValue(),
            'transaction_reference' => $line->getTransactionReference()->getValue(),
            'related_reference' => $line->getRelatedReference()->getValue(),
            'version_code' => $line->getVersionCode()->getValue(),
        ];
    }
    if ($line instanceof InitialStateLine) {
        $acc = $line->getAccount();
        return $base + [
            'paper_statement_seq' => $line->getPaperStatementSequenceNumber()->getValue(),
            'statement_seq' => $line->getStatementSequenceNumber()->getValue(),
            'account_type' => $acc->getNumberType()->getValue(),
            'is_iban' => $acc->getNumber()->isIbanNumber(),
            'account_number' => $acc->getNumber()->getValue(),
            'currency' => $acc->getCurrency()->getCurrencyCode(),
            'country' => $acc->getCountry()->getCountryCode(),
            'account_name' => $acc->getName()->getValue(),
            'account_description' => $acc->getDescription()->getValue(),
            'balance' => $line->getBalance()->getValue(),
            'date' => $line->getDate()->getValue()->format('Y-m-d'),
        ];
    }
    if ($line instanceof TransactionPart1Line) {
        $msg = $line->getMessageOrStructuredMessage();
        $sm = $msg->getStructuredMessage();
        return $base + [
            'seq' => $line->getSequenceNumber()->getValue(),
            'detail' => $line->getSequenceNumberDetail()->getValue(),
            'bank_reference' => $line->getBankReference()->getValue(),
            'amount' => $line->getAmount()->getValue(),
            'valuta_date' => $line->getValutaDate()->getValue()->format('Y-m-d'),
            'transaction_date' => $line->getTransactionDate()->getValue()->format('Y-m-d'),
            'statement_seq' => $line->getStatementSequenceNumber()->getValue(),
            'globalization_code' => $line->getGlobalizationCode()->getValue(),
            'message' => $msg->getMessage()?->getValue(),
            'structured_type' => $sm?->getType(),
            'structured_message' => $sm?->getStructuredMessage(),
        ];
    }
    if ($line instanceof TransactionPart2Line) {
        return $base + [
            'seq' => $line->getSequenceNumber()->getValue(),
            'detail' => $line->getSequenceNumberDetail()->getValue(),
            'message' => $line->getMessage()->getValue(),
            'client_reference' => $line->getClientReference()->getValue(),
            'other_bic' => $line->getOtherAccountBic()->getValue(),
            'category_purpose' => $line->getCategoryPurpose()->getValue(),
            'purpose' => $line->getPurpose()->getValue(),
            'iso_reason_return_code' => $line->getIsoReasonReturnCode()->getValue(),
        ];
    }
    if ($line instanceof TransactionPart3Line) {
        return $base + [
            'seq' => $line->getSequenceNumber()->getValue(),
            'detail' => $line->getSequenceNumberDetail()->getValue(),
            'other_account_full' => $line->getOtherAccountNumberAndCurrency()->getValue(),
            'other_name' => $line->getOtherAccountName()->getValue(),
            'message' => $line->getMessage()->getValue(),
        ];
    }
    if ($line instanceof InformationPart1Line) {
        $msg = $line->getMessageOrStructuredMessage();
        $sm = $msg->getStructuredMessage();
        $sdd = $sm?->getSepaDirectDebit();
        $out = $base + [
            'seq' => $line->getSequenceNumber()->getValue(),
            'detail' => $line->getSequenceNumberDetail()->getValue(),
            'bank_reference' => $line->getBankReference()->getValue(),
            'message' => $msg->getMessage()?->getValue(),
            'structured_type' => $sm?->getType(),
            'structured_message' => $sm?->getStructuredMessage(),
        ];
        if ($sdd !== null) {
            $out['sepa_direct_debit'] = [
                'settlement_date' => $sdd->getSettlementDate()->getValue()->format('Y-m-d'),
                'type' => $sdd->getType(),
                'scheme' => $sdd->getScheme(),
                'paid_reason' => $sdd->getPaidReason(),
                'creditor_identification_code' => $sdd->getCreditorIdentificationCode(),
                'mandate_reference' => $sdd->getMandateReference(),
            ];
        }
        return $out;
    }
    if ($line instanceof InformationPart2Line || $line instanceof InformationPart3Line) {
        return $base + [
            'seq' => $line->getSequenceNumber()->getValue(),
            'detail' => $line->getSequenceNumberDetail()->getValue(),
            'message' => $line->getMessage()->getValue(),
        ];
    }
    if ($line instanceof MessageLine) {
        return $base + [
            'seq' => $line->getSequenceNumber()->getValue(),
            'detail' => $line->getSequenceNumberDetail()->getValue(),
            'content' => $line->getContent()->getValue(),
        ];
    }
    if ($line instanceof NewStateLine) {
        return $base + [
            'statement_seq' => $line->getStatementSequenceNumber()->getValue(),
            'account_full' => $line->getAccount()->getValue(),
            'balance' => $line->getBalance()->getValue(),
            'date' => $line->getDate()->getValue()->format('Y-m-d'),
        ];
    }
    if ($line instanceof EndSummaryLine) {
        return $base + [
            'debet_amount' => $line->getDebetAmount()->getValue(),
            'credit_amount' => $line->getCreditAmount()->getValue(),
        ];
    }

    return $base;
}
